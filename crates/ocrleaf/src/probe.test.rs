use corpus::cases;
use corpus::pages_dir;

use super::*;
use crate::read_gray;

const TEMPLATES: &[u8] = include_bytes!("../data/templates.bin");
const BIGRAMS: &[u8] = include_bytes!("../data/bigram.bin");
const PAIRS: &[u8] = include_bytes!("../data/pairs.bin");

#[test]
fn a_page_probe_reads_a_page_as_the_public_reader_does() {
    let mut probe = PageProbe::new(TEMPLATES, PAIRS, BIGRAMS).unwrap();
    for (profile, dpi) in [("clean", 300), ("scan", 300), ("scan150", 150)] {
        let case = cases()
            .into_iter()
            .find(|case| case.page == "en-memo" && case.profile.name == profile)
            .unwrap();
        let page = case.build(&case.load_clean(&pages_dir()).unwrap());
        let image = &page.image;
        for language_model in [true, false] {
            let options = Options {
                language_model,
                ..Options::default()
            };
            let public = read_gray(
                image.width,
                image.height,
                Some(dpi),
                &image.pixels,
                &options,
            )
            .unwrap()
            .to_plain_string();
            let probed = probe
                .read(
                    &image.pixels,
                    image.width,
                    image.height,
                    dpi,
                    language_model,
                )
                .unwrap();
            assert_eq!(
                probed, public,
                "{profile} with the language model {language_model}"
            );
        }
    }
}
