use gitpm_ffi::{InstallTarget, ManagerOptions, PackageManager, PmError};

#[test]
fn invalid_ref_precedes_clone_failure() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("workspace");
    let manager =
        PackageManager::open(root.to_string_lossy().into(), ManagerOptions::default()).unwrap();
    // An existing directory without a repository would fail at clone time.
    let source = temp.path().to_string_lossy().into_owned();
    for reference in ["-x", ""] {
        let target = InstallTarget::Ref {
            reference: reference.into(),
        };
        assert!(matches!(
            manager.install(source.clone(), target, None, false),
            Err(PmError::InvalidArgument { message }) if message.contains("invalid git ref")
        ));
    }
}
