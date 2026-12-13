use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::{Error, SnpRecord};

#[derive(Debug, Clone, Serialize)]
pub struct ExtractionSummary {
    pub traits_found: usize,
    pub traits_missing: usize,
    pub clinical_found: usize,
    pub clinical_missing: usize,
}

#[derive(Debug, Clone, Copy)]
struct Target {
    category: &'static str,
    rsid: &'static str,
}

const TRAIT_TARGETS: &[Target] = &[
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs4680",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs4633",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs53576",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs2254298",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs6265",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs1800497",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs6277",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs6311",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs6313",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs25531",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs4570625",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs5751876",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs1801260",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs73598374",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs2472297",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs4410790",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs12927162",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs11121022",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs228697",
    },
    Target {
        category: "Neuro, mood, sleep & caffeine",
        rsid: "rs10830963",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs72921001",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs4481887",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs6591536",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs5020278",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs10427255",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs11856995",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs713598",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs1726866",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs10246939",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs35874116",
    },
    Target {
        category: "Sensory, taste, smell & reflexes",
        rsid: "rs838133",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs8176719",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs8176746",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs8176747",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs505922",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs601338",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs602662",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs4988235",
    },
    Target {
        category: "Blood group, secretor & digestion",
        rsid: "rs182549",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs12203592",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs2180439",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1160312",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs6152",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs6625163",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1998076",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs11803731",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs17646946",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs3827760",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs12913832",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1129038",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs7495174",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs16891982",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1426654",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1042602",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1805007",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1805008",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1805009",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs885479",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs2802292",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs2764264",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs4343",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs8192678",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1042713",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1042714",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs17602729",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1815739",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1042725",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs143384",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs17822931",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs1800012",
    },
    Target {
        category: "Appearance, hair, height, longevity & fitness",
        rsid: "rs12722",
    },
];

const CLINICAL_TARGETS: &[Target] = &[
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs33980500",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs13190932",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs2187668",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs7454108",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs4639334",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs7775228",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs6822844",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs3129716",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs731236",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs1544410",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs2228570",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs1800629",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs361525",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs1061622",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs3890745",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs11209026",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs2228145",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs1800795",
    },
    Target {
        category: "Immune, PsA, spine, celiac & vitamin D",
        rsid: "rs2275913",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs12208357",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs34130495",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs72552763",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs628031",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs622342",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs2289669",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs11212617",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1801282",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs11572080",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs10509681",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs9934336",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs3813008",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1799853",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1057910",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs776746",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs35599367",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs4244285",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs4986893",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs28399504",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1800566",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1695",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs4880",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs7501331",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs12934922",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1801133",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1801131",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1801394",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs1805087",
    },
    Target {
        category: "Drug response & PGx",
        rsid: "rs492602",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs738409",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs72613567",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs58542926",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs641738",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs1260326",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs2642438",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs12740374",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs11591147",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs6511720",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs1800775",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs16890979",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs734553",
    },
    Target {
        category: "Liver, lipids, urate & metabolic",
        rsid: "rs7903146",
    },
];

/// Write the two built-in, research-oriented target panels.
///
/// # Errors
///
/// Returns an error when an extract cannot be written.
pub fn write_panel_extracts(
    output_dir: &Path,
    records: &[SnpRecord],
) -> Result<ExtractionSummary, Error> {
    let mut by_rsid: BTreeMap<&str, Vec<&SnpRecord>> = BTreeMap::new();
    for record in records {
        by_rsid.entry(&record.rsid).or_default().push(record);
    }
    let traits = write_one(
        output_dir,
        "beyond_health_traits_extract.txt",
        TRAIT_TARGETS,
        &by_rsid,
    )?;
    let clinical = write_one(
        output_dir,
        "extended_clinical_pgx_extract.txt",
        CLINICAL_TARGETS,
        &by_rsid,
    )?;
    Ok(ExtractionSummary {
        traits_found: traits.0,
        traits_missing: traits.1,
        clinical_found: clinical.0,
        clinical_missing: clinical.1,
    })
}

fn write_one(
    output_dir: &Path,
    filename: &str,
    targets: &[Target],
    by_rsid: &BTreeMap<&str, Vec<&SnpRecord>>,
) -> Result<(usize, usize), Error> {
    let mut output = String::from(concat!(
        "# Sanitized derived SNP extract; not medical advice.\n",
        "rsid\tchr\tpos\ta1\ta2\tcategory\n",
    ));
    let mut found = 0;
    let mut missing = Vec::new();
    for target in targets {
        if let Some(records) = by_rsid.get(target.rsid) {
            found += 1;
            for record in records {
                let _ = writeln!(
                    output,
                    "{}\t{}\t{}\t{}\t{}\t{}\n",
                    record.rsid,
                    record.chromosome.label(),
                    record.position,
                    record.allele1,
                    record.allele2,
                    target.category
                );
            }
        } else {
            missing.push(target.rsid);
        }
    }
    output.push_str("\n# Missing rsIDs\n");
    for rsid in missing.iter().copied() {
        output.push_str(rsid);
        output.push('\n');
    }
    fs::write(output_dir.join(filename), output)?;
    Ok((found, missing.len()))
}
