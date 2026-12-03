// The acceptance tests for #248, kept out of test_mods.rs (its size cap); pulled in with include!.

#[cfg(all(test, unix))] // the fake agent is a shell script
mod composer_image_chip_test;
#[cfg(all(test, unix))]
mod composer_image_bomb_test;
#[cfg(all(test, unix))]
mod attachment_remove_names_test;
#[cfg(all(test, unix))]
mod sent_image_bubble_test;
#[cfg(test)]
mod image_viewer_name_test;
#[cfg(all(test, unix))]
mod status_ring_inner_test;
#[cfg(all(test, unix))]
mod sent_image_find_test;
#[cfg(all(test, unix))]
mod composer_thumbs_test;
include!("test_mods_round18.rs");
