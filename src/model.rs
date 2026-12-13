use std::cmp::Ordering;
use std::fmt::{Display, Formatter};

use serde::Serialize;

use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Chromosome(u8);

impl Chromosome {
    /// # Errors
    ///
    /// Returns an error when the code is not in the supported 1–26 range.
    pub fn from_code(code: u8) -> Result<Self, Error> {
        if (1..=26).contains(&code) {
            Ok(Self(code))
        } else {
            Err(Error::InvalidInput(format!(
                "chromosome code {code} is outside the supported 1-26 range"
            )))
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn label(self) -> String {
        match self.0 {
            23 => "X".to_owned(),
            24 => "Y".to_owned(),
            25 => "PAR".to_owned(),
            26 => "MT".to_owned(),
            code => code.to_string(),
        }
    }

    /// Parse the human-readable chromosome label used in chunk headers.
    ///
    /// # Errors
    ///
    /// Returns an error when the label is not one of `1`–`26`, `X`, `Y`,
    /// `PAR`, or `MT`.
    pub fn from_label(label: &str) -> Result<Self, Error> {
        let code = match label {
            "X" => 23,
            "Y" => 24,
            "PAR" => 25,
            "MT" => 26,
            value => value
                .parse::<u8>()
                .map_err(|_| Error::InvalidInput(format!("invalid chromosome label {value}")))?,
        };
        Self::from_code(code)
    }

    #[must_use]
    pub fn filename_label(self) -> String {
        match self.0 {
            23 => "chr23_X".to_owned(),
            24 => "chr24_Y".to_owned(),
            25 => "chr25_PAR".to_owned(),
            26 => "chr26_MT".to_owned(),
            code => format!("chr{code:02}"),
        }
    }
}

impl Display for Chromosome {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnpRecord {
    pub rsid: String,
    pub chromosome: Chromosome,
    pub position: u64,
    pub allele1: String,
    pub allele2: String,
}

impl SnpRecord {
    #[must_use]
    pub fn new(
        rsid: String,
        chromosome: Chromosome,
        position: u64,
        allele1: String,
        allele2: String,
    ) -> Self {
        Self {
            rsid,
            chromosome,
            position,
            allele1,
            allele2,
        }
    }

    #[must_use]
    pub fn genotype(&self) -> String {
        format!("{}{}", self.allele1, self.allele2)
    }

    #[must_use]
    pub fn canonical_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\n",
            self.rsid,
            self.chromosome.code(),
            self.position,
            self.genotype()
        )
    }

    #[must_use]
    pub fn is_no_call(&self) -> bool {
        self.allele1 == "0" && self.allele2 == "0"
    }

    #[must_use]
    pub fn is_homozygous(&self) -> bool {
        !self.is_no_call() && self.allele1 == self.allele2
    }

    #[must_use]
    pub fn is_heterozygous(&self) -> bool {
        !self.is_no_call() && self.allele1 != self.allele2
    }
}

impl Ord for SnpRecord {
    fn cmp(&self, other: &Self) -> Ordering {
        self.chromosome
            .cmp(&other.chromosome)
            .then(self.position.cmp(&other.position))
            .then(self.rsid.cmp(&other.rsid))
            .then(self.allele1.cmp(&other.allele1))
            .then(self.allele2.cmp(&other.allele2))
    }
}

impl PartialOrd for SnpRecord {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
