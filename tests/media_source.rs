use cordgeist::{
    api::{ActionSeq, MediaKind},
    media::prepare_import,
};

#[test]
fn source_names_do_not_inject_faults_or_escape_the_media_root() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    for name in ["hostile.png", "fault-mismatch.png"] {
        let source = root.path().join(name);
        std::fs::write(&source, include_bytes!("fixtures/synthetic.png")).unwrap();
        let prepare = || {
            prepare_import(
                source.to_str().unwrap(),
                MediaKind::Image,
                ActionSeq(1),
                root.path(),
            )
        };
        assert!(prepare().is_ok());
        let escaped = outside.path().join(name);
        std::fs::rename(&source, &escaped).unwrap();
        std::os::unix::fs::symlink(escaped, &source).unwrap();
        assert!(prepare().is_err());
    }
}

#[test]
fn oversized_source_reports_output_limit() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("large.png");
    std::fs::File::create(&file)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    assert!(matches!(
        prepare_import(
            file.to_str().unwrap(),
            MediaKind::Image,
            ActionSeq(1),
            root.path()
        ),
        Err(cordgeist::api::ErrorCode::OutputLimit)
    ));
}
