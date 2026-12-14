use performous_core::graph::{color, text_theme};

#[test]
fn shipped_score_template_preserves_coordinates_and_font() {
    let style = text_theme(include_str!("../data/themes/default/score_txt.svg")).unwrap();
    assert_eq!((style.width, style.height), (800.0, 600.0));
    assert_eq!((style.x, style.y), (277.86353, 317.25027));
    assert_eq!(style.font_size, 30.0);
    assert_eq!(style.font_family, "Goblin");
    assert_eq!(style.font_weight, "bold");
    assert_eq!(style.anchor, "start");
    assert_eq!(style.fill, [1.0; 4]);
    assert_eq!(style.stroke, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(style.miter_limit, 4.0);
}

#[test]
fn svg_namespace_and_property_order_control_text_style() {
    let xml = r##"<s:svg xmlns:s="http://www.w3.org/2000/svg" width="10,5px" height="6px">
        <text x="999" y="999" style="fill:red"/>
        <s:g><s:text x="-3.125" style="font-size:10.8px;font-family:A &amp; B;fill-opacity:0.2;fill:#123456;stroke:green;stroke-opacity:0.35;text-anchor:middle"/></s:g>
        <s:text x="8" y="2"/>
    </s:svg>"##;
    let style = text_theme(xml).unwrap();
    assert!(text_theme(&xml.replace("6px", "6em")).is_err());
    assert_eq!(
        (style.width, style.height, style.x, style.y),
        (10.5, 6.0, -3.125, 2.0)
    );
    assert_eq!(style.font_family, "A & B");
    assert_eq!(style.font_size, 10.0);
    assert_eq!(style.fill, color("#123456").channels);
    assert_eq!(style.stroke[3], 0.35);
    assert_eq!(style.anchor, "middle");
    assert!(
        text_theme(&xml.replace(" y=\"2\"", ""))
            .unwrap_err()
            .ends_with(" y")
    );
}
