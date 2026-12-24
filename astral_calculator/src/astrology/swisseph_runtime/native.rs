use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Timelike, Utc};
use swiss_eph as swe;

use crate::shared::error::RuntimeError;

const BUFFER: usize = 256;
const MAX_PATH_BYTES: usize = BUFFER - 1 - 13;
const EPH_MASK: i32 = swe::SEFLG_JPLEPH | swe::SEFLG_SWIEPH | swe::SEFLG_MOSEPH;

pub(crate) struct Session {
    path: PathBuf,
}

#[derive(Debug, Clone)]
pub(crate) struct NativePosition {
    pub values: [f64; 6],
    pub file: PathBuf,
    pub coverage: (f64, f64),
    pub denum: i32,
}

fn unavailable(message: impl Into<String>) -> RuntimeError {
    RuntimeError::EphemerisUnavailable(message.into())
}

fn message(buffer: &[std::ffi::c_char; BUFFER]) -> String {
    // The buffer starts zeroed and the Swiss ABI writes a NUL-terminated message.
    let bytes: Vec<u8> = buffer
        .iter()
        .map(|&c| c as u8)
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn valid_swiss_path(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_PATH_BYTES
        && !text.contains('\0')
        && !text.contains(';')
        && (!text.contains(':') || is_drive_path(text))
}

fn valid_source_filename(name: &str) -> bool {
    name.len() <= 32
        && name.ends_with(".se1")
        && ["sepl_", "seplm", "semo_", "semom", "seas_", "seasm"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
}

fn native_filename(message: &str) -> Option<String> {
    message
        .split(char::from(39))
        .find(|part| valid_source_filename(part))
        .map(str::to_owned)
}

fn checked_path(path: &Path) -> Result<(PathBuf, CString), RuntimeError> {
    let absolute = path
        .canonicalize()
        .map_err(|_| unavailable("configured ephemeris directory unavailable; check path"))?;
    if !absolute.is_dir() {
        return Err(unavailable("configured ephemeris path is not a directory"));
    }
    // Windows canonical paths use a verbatim prefix which Swiss does not accept.
    #[cfg(windows)]
    let absolute = {
        let s = absolute.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            PathBuf::from(format!(r"\\{rest}"))
        } else if let Some(rest) = s.strip_prefix(r"\\?\") {
            PathBuf::from(rest)
        } else {
            absolute
        }
    };
    let text = absolute
        .to_str()
        .ok_or_else(|| unavailable("non-UTF-8 ephemeris path"))?;
    if !valid_swiss_path(text) {
        return Err(unavailable(
            "ephemeris path exceeds Swiss limit or contains a path separator",
        ));
    }
    if let Some(env) = std::env::var_os("SE_EPHE_PATH").filter(|s| !s.is_empty()) {
        let env_path = Path::new(&env);
        if !env.to_str().is_some_and(valid_swiss_path)
            || env_path.canonicalize().ok() != path.canonicalize().ok()
        {
            return Err(unavailable(
                "SE_EPHE_PATH conflicts with configured ephemeris path",
            ));
        }
    }
    let c = CString::new(text).map_err(|_| unavailable("ephemeris path contains NUL"))?;
    Ok((absolute, c))
}

fn is_drive_path(text: &str) -> bool {
    cfg!(windows) && text.as_bytes().get(1) == Some(&b':') && !text[2..].contains([':', ';'])
}

impl Session {
    // Construct only while holding the process-wide Swiss lock.
    pub(crate) fn open(
        path: &Path,
        lon: f64,
        lat: f64,
        altitude: f64,
    ) -> Result<Self, RuntimeError> {
        let (path, c) = checked_path(path)?;
        if !lon.is_finite() || !lat.is_finite() || !altitude.is_finite() {
            return Err(RuntimeError::InvalidEngineRequest(
                "non-finite observer location".into(),
            ));
        }
        let path = path
            .canonicalize()
            .map_err(|_| unavailable("cannot resolve configured ephemeris directory"))?;
        // Swiss copies the path during this call. The lock protects its global state.
        unsafe {
            swe::swe_set_ephe_path(c.as_ptr());
            swe::swe_set_topo(lon, lat, altitude);
        }
        Ok(Self { path })
    }

    pub(crate) fn time(&self, date: DateTime<Utc>) -> Result<(f64, f64), RuntimeError> {
        if date.nanosecond() >= 1_000_000_000 {
            return Err(RuntimeError::InvalidEngineRequest(
                "leap second unsupported".into(),
            ));
        }
        let mut jd = [0.0; 2];
        let mut err = [0 as std::ffi::c_char; BUFFER];
        let seconds = f64::from(date.second()) + f64::from(date.nanosecond()) / 1e9;
        // Swiss writes two Julian dates and at most AS_MAXCH bytes of error text.
        let result = unsafe {
            swe::swe_utc_to_jd(
                date.year(),
                date.month() as i32,
                date.day() as i32,
                date.hour() as i32,
                date.minute() as i32,
                seconds,
                swe::SE_GREG_CAL,
                jd.as_mut_ptr(),
                err.as_mut_ptr(),
            )
        };
        if result < 0 || !jd.iter().all(|v| v.is_finite()) {
            return Err(unavailable(format!(
                "Swiss UTC conversion: {}",
                message(&err)
            )));
        }
        Ok((jd[0], jd[1]))
    }

    pub(crate) fn position(
        &self,
        jd: f64,
        body: i32,
        extra: i32,
    ) -> Result<NativePosition, RuntimeError> {
        let position =
            self.position_with_flags(jd, body, swe::SEFLG_SWIEPH | swe::SEFLG_SPEED | extra)?;
        // The Moon and main asteroids also use the planetary file for
        // barycentric Earth/Sun positions. Validate it before another native
        // calculation can replace Swiss's current-file state.
        if matches!(
            body,
            swe::SE_MOON
                | swe::SE_CHIRON
                | swe::SE_CERES
                | swe::SE_PALLAS
                | swe::SE_JUNO
                | swe::SE_VESTA
                | swe::SE_PHOLUS
        ) {
            self.file_data(jd, swe::SEFLG_SWIEPH, body, 0)?;
        }
        // A planet's apparent position can use a Moshier Moon even while
        // retaining the Swiss flag. Check that dependency without calculating
        // the apparent Sun, whose light-time may need a different file.
        if body != swe::SE_MOON {
            self.position_with_flags(jd, swe::SE_MOON, swe::SEFLG_SWIEPH | swe::SEFLG_SPEED)?;
        }
        Ok(position)
    }

    pub(crate) fn position_with_flags(
        &self,
        jd: f64,
        body: i32,
        requested: i32,
    ) -> Result<NativePosition, RuntimeError> {
        let mut values = [0.0; 6];
        let mut err = [0 as std::ffi::c_char; BUFFER];
        // Six doubles and AS_MAXCH error bytes satisfy the swe_calc_ut ABI.
        let flags =
            unsafe { swe::swe_calc_ut(jd, body, requested, values.as_mut_ptr(), err.as_mut_ptr()) };
        if flags < 0 || flags & EPH_MASK != swe::SEFLG_SWIEPH {
            return Err(self.source_failure(
                body,
                flags,
                native_filename(&message(&err)).as_deref(),
            ));
        }
        if !values.iter().all(|v| v.is_finite()) {
            return Err(unavailable(format!(
                "body {body}: non-finite Swiss position"
            )));
        }
        let slot = match body {
            swe::SE_MOON => 1,
            swe::SE_CHIRON
            | swe::SE_CERES
            | swe::SE_PALLAS
            | swe::SE_JUNO
            | swe::SE_VESTA
            | swe::SE_PHOLUS => 2,
            _ => 0,
        };
        let (file, coverage, denum) = self.file_data(jd, flags, body, slot)?;
        Ok(NativePosition {
            values,
            file,
            coverage,
            denum,
        })
    }

    fn file_data(
        &self,
        jd: f64,
        flags: i32,
        body: i32,
        slot: i32,
    ) -> Result<(PathBuf, (f64, f64), i32), RuntimeError> {
        let mut start = 0.0;
        let mut end = 0.0;
        let mut denum = 0;
        // The returned pointer is Swiss-owned. Copy it before releasing the lock.
        let ptr = unsafe { swe::swe_get_current_file_data(slot, &mut start, &mut end, &mut denum) };
        if ptr.is_null() {
            return Err(unavailable(format!(
                "body {body}: no file provenance ({})",
                "native source unavailable"
            )));
        }
        // Swiss returns a pointer to a NUL-terminated internal filename while locked.
        let name = unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .map_err(|_| unavailable("non-UTF-8 Swiss filename"))?;
        let file = PathBuf::from(name).canonicalize().map_err(|_| {
            self.source_failure(
                body,
                flags,
                Path::new(name).file_name().and_then(|n| n.to_str()),
            )
        })?;
        if file.parent() != Some(self.path.as_path()) {
            return Err(unavailable(
                "Swiss used an unexpected source file; check ephemeris path",
            ));
        }
        // File bounds are TT, while swe_calc_ut takes UT1.
        let tt = jd + unsafe { swe::swe_deltat_ex(jd, flags, std::ptr::null_mut()) };
        if !start.is_finite() || !end.is_finite() || !tt.is_finite() || tt < start || tt > end {
            return Err(RuntimeError::EphemerisCoverage(format!(
                "body {body}: date outside {} coverage",
                file.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Swiss file")
            )));
        }
        Ok((file, (start, end), denum))
    }

    fn source_failure(&self, body: i32, flags: i32, filename: Option<&str>) -> RuntimeError {
        let Some(name) = filename.filter(|name| valid_source_filename(name)) else {
            return unavailable(format!(
                "body {body}: non-Swiss source (flags {flags}); check ephemeris files"
            ));
        };
        // The native diagnostic identifies the file actually attempted, including
        // boundary and BCE naming. The locally supported series spans 18–29.
        let suffix = name.get(4..);
        let ancient = suffix.is_some_and(|s| s.starts_with('m'));
        let block = suffix
            .and_then(|s| s.strip_prefix('_').or_else(|| s.strip_prefix('m')))
            .and_then(|s| s.strip_suffix(".se1"))
            .and_then(|s| s.parse::<u32>().ok());
        if ancient || block.is_some_and(|block| !(18..30).contains(&block)) {
            return RuntimeError::EphemerisCoverage(format!(
                "date outside local coverage ({name})"
            ));
        }
        unavailable(format!(
            "required {name} unavailable (native flags {flags}); check ephemeris files"
        ))
    }

    pub(crate) fn altitude(
        &self,
        jd: f64,
        geo: [f64; 3],
        equatorial: [f64; 3],
    ) -> Result<f64, RuntimeError> {
        let mut geo = geo;
        let mut equatorial = equatorial;
        let mut horizontal = [0.0; 3];
        // Swiss reads three coordinates and writes three horizontal values under the session lock.
        unsafe {
            swe::swe_azalt(
                jd,
                swe::SE_EQU2HOR,
                geo.as_mut_ptr(),
                1013.25,
                10.0,
                equatorial.as_mut_ptr(),
                horizontal.as_mut_ptr(),
            )
        };
        if !horizontal.iter().all(|v| v.is_finite()) {
            return Err(RuntimeError::InvalidHouseGeometry(
                "non-finite horizontal position".into(),
            ));
        }
        Ok(horizontal[1])
    }

    pub(crate) fn houses(
        &self,
        jd: f64,
        lat: f64,
        lon: f64,
        system: u8,
    ) -> Result<([f64; 12], f64, f64), RuntimeError> {
        if !matches!(system, b'P' | b'W' | b'E' | b'O') {
            return Err(RuntimeError::InvalidHouseGeometry(
                "unsupported house system".into(),
            ));
        }
        let mut cusps = [0.0; 13];
        let mut angles = [0.0; 10];
        // Swiss requires 13 cusp slots and 10 angle slots.
        let result = unsafe {
            swe::swe_houses(
                jd,
                lat,
                lon,
                i32::from(system),
                cusps.as_mut_ptr(),
                angles.as_mut_ptr(),
            )
        };
        if result < 0
            || !cusps[1..]
                .iter()
                .chain(angles[..2].iter())
                .all(|v| v.is_finite())
        {
            return Err(RuntimeError::InvalidHouseGeometry(format!(
                "house system {} unavailable at latitude {lat}",
                char::from(system)
            )));
        }
        let mut result = [0.0; 12];
        result.copy_from_slice(&cusps[1..]);
        Ok((result, angles[0], angles[1]))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // The session is created and dropped under the Swiss lock on the same thread.
        // All native-owned data have been copied before this closes the file handles.
        unsafe { swe::swe_close() };
    }
}
