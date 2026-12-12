mod schema {
    genotype_macro::import_types!("tests/schema/message.type");
}

#[test]
fn imports_related_types_into_the_same_module() {
    let message = schema::Message {
        sender: schema::Person { name: "Ada".into() },
        text: "hi".into(),
    };
    assert_eq!(message.sender.name, "Ada");
}
