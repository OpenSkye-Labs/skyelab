//! Acceptance (#324): T3's attachment limits. 100 files a message, images up to 10 MiB, other files up to 5 MiB, and
//! 80 MiB in all; the agent refuses a prompt past them before anything starts.
#![cfg(unix)]

#[path = "common/composer.rs"]
mod composer;

use composer::{bound, launch, recorder};
use skyelab_agent::{
    Attachment, MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS, MAX_IMAGE_BYTES, MAX_TOTAL_BYTES,
    check_limits, start_with_bin,
};
use skyelab_core::Provider;

/// A GIF of `len` bytes: kind comes from the magic bytes, and GIFs are never re-encoded.
fn gif(len: usize) -> Vec<u8> {
    let mut d = b"GIF89a".to_vec();
    d.resize(len, 0);
    d
}

#[test]
fn t3_limits() {
    assert_eq!(MAX_ATTACHMENTS, 100);
    assert_eq!(MAX_IMAGE_BYTES, 10 << 20);
    assert_eq!(MAX_TOTAL_BYTES, 80 << 20);
}

#[test]
fn an_image_may_be_10_mib_and_other_files_5() {
    assert!(Attachment::new("a.gif", gif(MAX_IMAGE_BYTES)).is_ok());
    let err = Attachment::new("a.gif", gif(MAX_IMAGE_BYTES + 1)).expect_err("over");
    assert!(format!("{err:#}").contains("10 MB"), "{err:#}");
    assert!(Attachment::new("a.txt", vec![b'a'; MAX_ATTACHMENT_BYTES]).is_ok());
    assert!(Attachment::new("a.txt", vec![b'a'; MAX_ATTACHMENT_BYTES + 1]).is_err());
}

#[test]
fn a_hundred_files_go_and_the_next_is_refused() {
    let one = Attachment::new("a.txt", b"x".to_vec()).expect("text");
    assert!(check_limits(&vec![one.clone(); MAX_ATTACHMENTS]).is_ok());
    let err = check_limits(&vec![one.clone(); MAX_ATTACHMENTS + 1]).expect_err("101");
    assert!(format!("{err:#}").contains("100 files"), "{err:#}");

    let f = bound(Provider::Claude);
    let bin = recorder(&f);
    let many = vec![one; MAX_ATTACHMENTS + 1];
    assert!(start_with_bin(&bin, &f.config, &launch(&f, None, None, &many)).is_err());
}

#[test]
fn more_than_80_mib_in_all_is_refused() {
    let big = Attachment::new("a.gif", gif(MAX_IMAGE_BYTES)).expect("gif");
    assert!(
        check_limits(&vec![big.clone(); 8]).is_ok(),
        "exactly 80 MiB"
    );
    let small = Attachment::new("b.txt", b"x".to_vec()).expect("text");
    let mut over = vec![big; 8];
    over.push(small);
    let err = check_limits(&over).expect_err("over 80 MiB");
    assert!(format!("{err:#}").contains("80 MB"), "{err:#}");

    let f = bound(Provider::Claude);
    let bin = recorder(&f);
    assert!(start_with_bin(&bin, &f.config, &launch(&f, None, None, &over)).is_err());
}
