use sqlx::{pool::PoolConnection, Connection, PgPool, Postgres, Transaction};

/// Discard connections whose transaction was interrupted, including during BEGIN.
pub(crate) struct TransactionConnection {
    connection: PoolConnection<Postgres>,
    finished: bool,
}

impl TransactionConnection {
    pub(crate) async fn acquire(pool: &PgPool) -> Result<Self, sqlx::Error> {
        Ok(Self {
            connection: pool.acquire().await?,
            finished: false,
        })
    }

    pub(crate) async fn begin(&mut self) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
        self.connection.begin().await
    }

    pub(crate) fn confirm_finished(&mut self) {
        self.finished = true;
    }
}

impl Drop for TransactionConnection {
    fn drop(&mut self) {
        if !self.finished {
            self.connection.close_on_drop();
        }
    }
}
