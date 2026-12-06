//! `login.totp_last_step`: the last accepted TOTP time step, so a code is
//! accepted at most once (RFC 6238 §5.2).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Login {
    Table,
    TotpLastStep,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Login::Table)
                    .add_column_if_not_exists(
                        ColumnDef::new(Login::TotpLastStep).big_integer().null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Login::Table)
                    .drop_column(Login::TotpLastStep)
                    .to_owned(),
            )
            .await
    }
}
