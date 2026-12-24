// Written for solidcorex. Apache-2.0.
//! The NIST PMI files, for the tests of callouts and views.

use scx_p21::Exchange;

/// The files of the corpus with PMI, by name.
pub(super) fn files() -> Vec<(String, Exchange)> {
    let Some(dir) = std::env::var_os("SCX_CORPUS_CACHE").map(std::path::PathBuf::from) else {
        eprintln!("SCX_CORPUS_CACHE not set: the NIST PMI files are not read");
        return Vec::new();
    };
    let dir = dir.join("nist-pmi/NIST-PMI-STEP-Files");
    let mut paths = Vec::new();
    for d in [dir.join("AP203 with PMI"), dir] {
        let Ok(list) = std::fs::read_dir(&d) else {
            eprintln!("{} is not there: not read", d.display());
            continue;
        };
        let mut found: Vec<_> = list
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "stp"))
            .collect();
        found.sort();
        paths.extend(found);
    }
    paths
        .into_iter()
        .map(|p| {
            let bytes = std::fs::read(&p).unwrap();
            let ex = scx_p21::parse(&String::from_utf8_lossy(&bytes))
                .unwrap()
                .exchange;
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (name.trim_start_matches("nist_").to_owned(), ex)
        })
        .collect()
}
