//! Generated test PDFs (the repository is public: no real document ever goes into a test).

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, EncryptionState, EncryptionVersion, Object, Permissions, Stream};
use std::path::Path;

fn page_with(doc: &mut Document, pages_id: lopdf::ObjectId, resources: lopdf::Dictionary, ops: Vec<Operation>) -> lopdf::ObjectId {
    let content = doc.add_object(Stream::new(dictionary! {}, Content { operations: ops }.encode().expect("content encodes")));
    doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content,
        "Resources" => resources,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    })
}

fn finish(mut doc: Document, pages_id: lopdf::ObjectId, kids: Vec<lopdf::ObjectId>) -> Document {
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids.into_iter().map(Object::from).collect::<Vec<_>>(),
            "Count" => count,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc
}

fn text_doc(pages: &[&str]) -> Document {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let kids = pages
        .iter()
        .map(|text| {
            let resources = dictionary! { "Font" => dictionary! { "F1" => font } };
            let ops = vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 11.into()]),
                Operation::new("Td", vec![50.into(), 780.into()]),
                Operation::new("Tj", vec![Object::string_literal(*text)]),
                Operation::new("ET", vec![]),
            ];
            page_with(&mut doc, pages_id, resources, ops)
        })
        .collect();
    finish(doc, pages_id, kids)
}

fn save(mut doc: Document, path: &Path) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    doc.save(path).expect("PDF saves");
}

/// A PDF with one text page per entry.
pub fn text_pdf(path: &Path, pages: &[&str]) {
    save(text_doc(pages), path);
}

/// A PDF whose only page is an image (a scan) with the bytes of `jpeg`.
pub fn scanned_pdf(path: &Path, jpeg: &[u8]) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 1240, "Height" => 1754,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "Filter" => "DCTDecode",
        },
        jpeg.to_vec(),
    ));
    let resources = dictionary! { "XObject" => dictionary! { "Im1" => image } };
    let ops = vec![
        Operation::new("q", vec![]),
        Operation::new("cm", vec![595.into(), 0.into(), 0.into(), 842.into(), 0.into(), 0.into()]),
        Operation::new("Do", vec!["Im1".into()]),
        Operation::new("Q", vec![]),
    ];
    let page = page_with(&mut doc, pages_id, resources, ops);
    save(finish(doc, pages_id, vec![page]), path);
}

/// A PDF that opens only with `password`.
pub fn encrypted_pdf(path: &Path, text: &str, password: &str) {
    let mut doc = text_doc(&[text]);
    doc.trailer.set(
        "ID",
        vec![Object::string_literal("0123456789abcdef"), Object::string_literal("0123456789abcdef")],
    );
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: password,
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    })
    .expect("encryption state");
    doc.encrypt(&state).expect("PDF encrypts");
    save(doc, path);
}
