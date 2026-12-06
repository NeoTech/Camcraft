//! The format of the model bytes that an importer writes, found by their content and not by a name:
//! the host compares it with the entry's declared `formats` before the bytes reach the import path. And the
//! plugin id rule, which makes an id safe as a folder name.

use camcraft_plugin::ModelFormat;

/// A binary STL head: 80 header bytes, then the facet count.
fn binary_stl(header: &[u8], count: u32, body: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes[..header.len()].copy_from_slice(header);
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend(std::iter::repeat_n(0u8, body));
    bytes
}

#[test]
fn each_format_is_found_by_its_content() {
    let cases: [(&[u8], ModelFormat); 7] = [
        (b"solid cube\n facet normal 0 0 1\n", ModelFormat::Stl),
        (b"ISO-10303-21;\nHEADER;\n", ModelFormat::Step),
        (b"\xef\xbb\xbf  ISO-10303-21;\nHEADER;\n", ModelFormat::Step),
        (b"# a triangle\n\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", ModelFormat::Obj),
        (b"mtllib a.mtl\no part\n", ModelFormat::Obj),
        // A long first comment whose two-byte character the 84-byte STL head cuts is still OBJ text.
        ("# a comment of eighty-three bytes, then a two-byte character: .....................\u{e9}\nv 0 0 0\n".as_bytes(), ModelFormat::Obj),
        (b"PK\x03\x04\x14\x00rest of a zip", ModelFormat::Sc),
    ];
    for (bytes, format) in cases {
        assert_eq!(ModelFormat::sniff(bytes), Some(format), "{}", String::from_utf8_lossy(bytes));
    }
}

#[test]
fn a_binary_stl_is_found_by_its_head() {
    // One facet, the size of the count; a head of zero bytes that declares a huge count is also STL, and
    // the STL reader judges the count.
    assert_eq!(ModelFormat::sniff(&binary_stl(b"made by a test", 1, 50)), Some(ModelFormat::Stl));
    assert_eq!(ModelFormat::sniff(&binary_stl(b"", 30_000_001, 0)), Some(ModelFormat::Stl));
    // A binary STL whose header starts with `solid` and whose size fits its count is STL as well.
    assert_eq!(ModelFormat::sniff(&binary_stl(b"solid but binary", 2, 100)), Some(ModelFormat::Stl));
}

#[test]
fn other_bytes_are_in_no_format() {
    for bytes in [
        &b""[..],
        b"OFF\n8 6 0\n",
        b"plain text that is no mesh\n",
        b"{\"json\": true}",
        b"  solid with spaces first\n",
        b"vertex 1 2 3\n",
        &[0u8; 40][..],
    ] {
        assert_eq!(ModelFormat::sniff(bytes), None, "{}", String::from_utf8_lossy(bytes));
    }
}

#[test]
fn a_plugin_id_is_a_safe_folder_name() {
    for good in ["off-importer", "a", "mesh2"] {
        assert!(camcraft_plugin::is_plugin_id(good), "{good}");
    }
    for bad in ["", "-a", "a-", "A", "a/b", "..", ".grants", "a b", &"x".repeat(65)] {
        assert!(!camcraft_plugin::is_plugin_id(bad), "{bad}");
    }
}
