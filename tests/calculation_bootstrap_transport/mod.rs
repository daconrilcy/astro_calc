use std::process::Command;

pub(super) const DIRECT: &str = "isolated-recette-direct";

pub(super) fn address(container: &str) -> (&'static str, u16) {
    if container == DIRECT {
        assert_eq!(
            std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_TEST_HOST").as_deref(),
            Ok("astral-calcul-p5-pg")
        );
        ("astral-calcul-p5-pg", 5432)
    } else {
        let port = std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_PORT")
            .expect("set ASTRAL_CALCULATION_BOOTSTRAP_PORT")
            .parse()
            .expect("valid host port");
        ("127.0.0.1", port)
    }
}

pub(super) fn psql(container: &str, database: &str) -> Command {
    let mut command = if container == DIRECT {
        assert_eq!(
            std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_TEST_HOST").as_deref(),
            Ok("astral-calcul-p5-pg")
        );
        let mut command = Command::new("psql");
        command.args(["-h", "astral-calcul-p5-pg", "-p", "5432"]);
        command
    } else {
        let mut command = Command::new("docker");
        command.args(["exec", container, "psql"]);
        command
    };
    command.args([
        "-X",
        "-q",
        "-t",
        "-A",
        "-v",
        "ON_ERROR_STOP=1",
        "-U",
        "postgres",
        "-d",
        database,
    ]);
    command
}
