//! Which account may run where: a folder's binding is its project's default, and a project can turn accounts off.

use crate::{Account, AccountsConfig};
use anyhow::Result;
use std::path::Path;

impl AccountsConfig {
    pub fn default_for(&self, _dir: &Path) -> Option<&Account> {
        todo!()
    }

    pub fn check_use(&self, _dir: &Path, _account: &Account) -> Result<()> {
        todo!()
    }

    pub fn allowed_accounts(&self, _dir: &Path) -> Vec<&Account> {
        todo!()
    }
}
