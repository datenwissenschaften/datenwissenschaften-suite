//! The user's own company: who submits the reports. Kept in the data file, never in the code.

use crate::{Result, Store};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Company {
    pub name: String,
    /// Address lines, separated by line breaks.
    pub address: String,
    /// Image files for the report footer and above the "Submitted by" line; empty means none.
    pub logo_path: String,
    pub signature_path: String,
    /// The text after "Submitted by"; empty means the company name.
    pub submitted_by: String,
}

impl Store {
    /// The company; all fields empty until it was saved once.
    pub fn company(&self) -> Result<Company> {
        let company = self
            .conn
            .query_row(
                "SELECT name, address, logo_path, signature_path, submitted_by FROM company WHERE id = 1",
                [],
                |r| {
                    Ok(Company {
                        name: r.get(0)?,
                        address: r.get(1)?,
                        logo_path: r.get(2)?,
                        signature_path: r.get(3)?,
                        submitted_by: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(company.unwrap_or_default())
    }

    pub fn set_company(&self, c: &Company) -> Result<()> {
        self.conn.execute(
            "INSERT INTO company VALUES (1, ?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO UPDATE
             SET name = ?1, address = ?2, logo_path = ?3, signature_path = ?4, submitted_by = ?5",
            params![
                c.name.trim(),
                c.address.trim(),
                c.logo_path.trim(),
                c.signature_path.trim(),
                c.submitted_by.trim()
            ],
        )?;
        Ok(())
    }
}
