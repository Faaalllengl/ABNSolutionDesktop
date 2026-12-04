use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

use crate::document_models::{ClientDocumentData, DocumentItem, OrderDocumentData};
use crate::{AppError, ErrorCode, Result};

#[derive(Clone)]
enum XmlNode {
    Element {
        start: BytesStart<'static>,
        children: Vec<XmlNode>,
        end: BytesEnd<'static>,
    },
    Empty(BytesStart<'static>),
    Other(Event<'static>),
}

fn docx_error() -> AppError {
    AppError::new(ErrorCode::Io, "Не удалось сформировать DOCX-документ")
}

fn element_name(start: &BytesStart<'_>) -> Vec<u8> {
    start.local_name().as_ref().to_vec()
}

fn parse_xml(bytes: &[u8]) -> Result<Vec<XmlNode>> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut roots = Vec::new();
    let mut stack: Vec<(BytesStart<'static>, Vec<XmlNode>)> = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|_| docx_error())?
            .into_owned();
        match event {
            Event::Start(start) => stack.push((start, Vec::new())),
            Event::End(end) => {
                let (start, children) = stack.pop().ok_or_else(docx_error)?;
                let node = XmlNode::Element {
                    start,
                    children,
                    end,
                };
                if let Some((_, parent)) = stack.last_mut() {
                    parent.push(node);
                } else {
                    roots.push(node);
                }
            }
            Event::Eof => break,
            Event::Empty(start) => {
                let node = XmlNode::Empty(start);
                if let Some((_, parent)) = stack.last_mut() {
                    parent.push(node);
                } else {
                    roots.push(node);
                }
            }
            other => {
                let node = XmlNode::Other(other);
                if let Some((_, parent)) = stack.last_mut() {
                    parent.push(node);
                } else {
                    roots.push(node);
                }
            }
        }
        buffer.clear();
    }
    if stack.is_empty() {
        Ok(roots)
    } else {
        Err(docx_error())
    }
}

fn write_nodes(nodes: &[XmlNode], writer: &mut Writer<Vec<u8>>) -> Result<()> {
    for node in nodes {
        match node {
            XmlNode::Element {
                start,
                children,
                end,
            } => {
                writer
                    .write_event(Event::Start(start.clone()))
                    .map_err(|_| docx_error())?;
                write_nodes(children, writer)?;
                writer
                    .write_event(Event::End(end.clone()))
                    .map_err(|_| docx_error())?;
            }
            XmlNode::Empty(start) => writer
                .write_event(Event::Empty(start.clone()))
                .map_err(|_| docx_error())?,
            XmlNode::Other(event) => writer
                .write_event(event.clone())
                .map_err(|_| docx_error())?,
        }
    }
    Ok(())
}

fn is_element(node: &XmlNode, local: &[u8]) -> bool {
    match node {
        XmlNode::Element { start, .. } | XmlNode::Empty(start) => element_name(start) == local,
        XmlNode::Other(_) => false,
    }
}

fn text_value(event: &Event<'static>) -> Option<String> {
    match event {
        Event::Text(text) => {
            let decoded = String::from_utf8_lossy(text.as_ref());
            quick_xml::escape::unescape(&decoded)
                .ok()
                .map(|s| s.into_owned())
        }
        Event::CData(data) => Some(String::from_utf8_lossy(data.as_ref()).into_owned()),
        _ => None,
    }
}

fn collect_text(nodes: &[XmlNode], output: &mut String) {
    for node in nodes {
        if let XmlNode::Element {
            start, children, ..
        } = node
        {
            if element_name(start) == b"t" {
                for child in children {
                    if let XmlNode::Other(event) = child
                        && let Some(text) = text_value(event) {
                            output.push_str(&text);
                        }
                }
            } else {
                collect_text(children, output);
            }
        }
    }
}

fn replace_text_nodes(nodes: &mut [XmlNode], replacement: &str, wrote: &mut bool) {
    for node in nodes {
        if let XmlNode::Empty(start) = node
            && element_name(start) == b"t" {
                let mut start = start.clone();
                if !*wrote && (replacement.starts_with(' ') || replacement.ends_with(' ')) {
                    start.push_attribute(("xml:space", "preserve"));
                }
                let text = BytesText::new(if !*wrote { replacement } else { "" });
                *node = XmlNode::Element {
                    start,
                    children: vec![XmlNode::Other(Event::Text(text.into_owned()))],
                    end: BytesEnd::new("w:t"),
                };
                *wrote = true;
                continue;
            }
        if let XmlNode::Element {
            start, children, ..
        } = node
        {
            if element_name(start) == b"t" {
                let text_event = BytesText::new(if !*wrote { replacement } else { "" });
                children.retain(|child| {
                    !matches!(child, XmlNode::Other(Event::Text(_) | Event::CData(_)))
                });
                children.push(XmlNode::Other(Event::Text(text_event.into_owned())));
                let has_xml_space = start.attributes().with_checks(false).any(|attribute| {
                    attribute
                        .map(|attribute| attribute.key.as_ref() == b"xml:space")
                        .unwrap_or(false)
                });
                if !*wrote
                    && !has_xml_space
                    && (replacement.starts_with(' ') || replacement.ends_with(' '))
                {
                    start.push_attribute(("xml:space", "preserve"));
                }
                *wrote = true;
            } else {
                replace_text_nodes(children, replacement, wrote);
            }
        }
    }
}

fn paragraph_text(node: &XmlNode) -> String {
    let mut value = String::new();
    if let XmlNode::Element { children, .. } = node {
        collect_text(children, &mut value);
    }
    value
}

fn replace_paragraphs(nodes: &mut [XmlNode], replacements: &[(String, String)]) {
    for node in nodes {
        if is_element(node, b"p") {
            let original = paragraph_text(node);
            if original.is_empty() {
                continue;
            }
            let mut updated = original.clone();
            for (old, new) in replacements {
                updated = updated.replace(old, new);
            }
            if updated != original
                && let XmlNode::Element { children, .. } = node {
                    replace_text_nodes(children, &updated, &mut false);
                }
        } else if let XmlNode::Element { children, .. } = node {
            replace_paragraphs(children, replacements);
        }
    }
}

fn nth_element_mut<'a>(
    nodes: &'a mut [XmlNode],
    local: &[u8],
    target: usize,
    seen: &mut usize,
) -> Option<&'a mut XmlNode> {
    for node in nodes {
        if is_element(node, local) {
            if *seen == target {
                return Some(node);
            }
            *seen += 1;
        }
        if let XmlNode::Element { children, .. } = node
            && let Some(found) = nth_element_mut(children, local, target, seen) {
                return Some(found);
            }
    }
    None
}

fn direct_element_indexes(nodes: &[XmlNode], local: &[u8]) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| is_element(node, local).then_some(index))
        .collect()
}

fn set_cell_text(cell: &mut XmlNode, value: &str) {
    if let XmlNode::Element { children, .. } = cell {
        let mut first = true;
        for child in children {
            if is_element(child, b"p") {
                if first {
                    if let XmlNode::Element { children, .. } = child {
                        let mut wrote = false;
                        replace_text_nodes(children, value, &mut wrote);
                        if !wrote {
                            insert_text_in_first_run(children, value);
                        }
                    }
                    first = false;
                } else if let XmlNode::Element { children, .. } = child {
                    replace_text_nodes(children, "", &mut true);
                }
            }
        }
    }
}

fn insert_text_in_first_run(nodes: &mut [XmlNode], value: &str) -> bool {
    for node in nodes {
        if is_element(node, b"r") {
            if let XmlNode::Element { children, .. } = node {
                let text = BytesText::new(value);
                children.push(XmlNode::Element {
                    start: BytesStart::new("w:t").to_owned(),
                    children: vec![XmlNode::Other(Event::Text(text.into_owned()))],
                    end: BytesEnd::new("w:t"),
                });
                return true;
            }
        } else if let XmlNode::Element { children, .. } = node
            && insert_text_in_first_run(children, value) {
                return true;
            }
    }
    false
}

fn fill_appendix(root: &mut [XmlNode], items: &[DocumentItem], total: f64) -> Result<()> {
    let mut seen = 0;
    let table = nth_element_mut(root, b"tbl", 1, &mut seen).ok_or_else(docx_error)?;
    let XmlNode::Element { children, .. } = table else {
        return Err(docx_error());
    };
    let mut row_indexes = direct_element_indexes(children, b"tr");
    if row_indexes.len() < 4 {
        return Err(docx_error());
    }
    let mut capacity = row_indexes.len() - 4;
    while items.len() > capacity {
        row_indexes = direct_element_indexes(children, b"tr");
        let source_index = row_indexes[row_indexes.len() - 3];
        let insert_index = *row_indexes.last().ok_or_else(docx_error)?;
        let row_copy = children[source_index].clone();
        children.insert(insert_index, row_copy);
        capacity += 1;
    }
    row_indexes = direct_element_indexes(children, b"tr");
    for index in 0..capacity {
        let row = &mut children[row_indexes[2 + index]];
        let XmlNode::Element {
            children: cells, ..
        } = row
        else {
            return Err(docx_error());
        };
        let cell_indexes = direct_element_indexes(cells, b"tc");
        if cell_indexes.len() < 6 {
            return Err(docx_error());
        }
        let values = if let Some(item) = items.get(index) {
            vec![
                item.russian_name
                    .as_deref()
                    .filter(|v| !v.is_empty())
                    .unwrap_or(&item.product_name)
                    .to_owned(),
                item.article.clone(),
                if item.quantity == 0.0 {
                    String::new()
                } else if item.quantity.fract() == 0.0 {
                    format!("{:.1}", item.quantity)
                } else {
                    item.quantity.to_string()
                },
                String::new(),
                format!(
                    "{:.2} USD",
                    crate::formatting::python_round(item.unit_price_usd, 2)
                ),
                format!(
                    "{:.2} USD",
                    crate::formatting::python_round(item.total_price_usd, 2)
                ),
            ]
        } else {
            vec![String::new(); 6]
        };
        for (cell_index, value) in cell_indexes.iter().take(6).zip(values) {
            if !is_vertical_merge_continuation(&cells[*cell_index]) {
                set_cell_text(&mut cells[*cell_index], &value);
            }
        }
    }
    row_indexes = direct_element_indexes(children, b"tr");
    let total_index = 2 + capacity;
    let row = children
        .get_mut(row_indexes[total_index])
        .ok_or_else(docx_error)?;
    let XmlNode::Element {
        children: cells, ..
    } = row
    else {
        return Err(docx_error());
    };
    let cell_indexes = direct_element_indexes(cells, b"tc");
    if cell_indexes.len() < 2 {
        return Err(docx_error());
    }
    for index in &cell_indexes[..cell_indexes.len() - 1] {
        set_cell_text(&mut cells[*index], "Total / Всего");
    }
    let value = format!("{:.2} USD", crate::formatting::python_round(total, 2));
    set_cell_text(
        &mut cells[*cell_indexes.last().ok_or_else(docx_error)?],
        &value,
    );
    Ok(())
}

fn is_vertical_merge_continuation(node: &XmlNode) -> bool {
    match node {
        XmlNode::Element { children, .. } => children.iter().any(|child| {
            if is_element(child, b"vMerge") {
                match child {
                    XmlNode::Element { start, .. } | XmlNode::Empty(start) => {
                        let value =
                            start
                                .attributes()
                                .with_checks(false)
                                .flatten()
                                .find_map(|attr| {
                                    (attr.key.local_name().as_ref() == b"val")
                                        .then(|| attr.unescape_value().ok().map(|v| v.into_owned()))
                                        .flatten()
                                });
                        value.as_deref().is_none_or(|value| value == "continue")
                    }
                    XmlNode::Other(_) => false,
                }
            } else {
                is_vertical_merge_continuation(child)
            }
        }),
        XmlNode::Empty(_) | XmlNode::Other(_) => false,
    }
}

fn compact_contract_header(root: &mut [XmlNode]) {
    let mut table_seen = 0;
    let Some(table) = nth_element_mut(root, b"tbl", 0, &mut table_seen) else {
        return;
    };
    let XmlNode::Element { children: rows, .. } = table else {
        return;
    };
    let row_indexes = direct_element_indexes(rows, b"tr");
    let Some(row) = row_indexes.first().and_then(|index| rows.get_mut(*index)) else {
        return;
    };
    let XmlNode::Element {
        children: cells, ..
    } = row
    else {
        return;
    };
    let cell_indexes = direct_element_indexes(cells, b"tc");
    let Some(cell) = cell_indexes.get(2).and_then(|index| cells.get_mut(*index)) else {
        return;
    };
    let mut paragraphs = Vec::new();
    if let XmlNode::Element { children, .. } = cell {
        collect_matching_paragraphs_mut(children, &mut paragraphs);
    }
    for paragraph in paragraphs {
        let text = paragraph_text(paragraph);
        if !(text.contains("CONTRACT") || text.contains("September") || text.contains("January")) {
            continue;
        }
        let XmlNode::Element { children, .. } = paragraph else {
            continue;
        };
        let ppr_index = children.iter().position(|node| is_element(node, b"pPr"));
        let ppr = if let Some(index) = ppr_index {
            &mut children[index]
        } else {
            children.insert(0, empty_element("w:pPr", None));
            &mut children[0]
        };
        if let XmlNode::Element {
            children: properties,
            ..
        } = ppr
        {
            set_empty_child(properties, "w:keepLines", None);
        }
        set_run_font_size(children, "18");
    }
}

fn empty_element(name: &str, attribute: Option<(&str, &str)>) -> XmlNode {
    let mut start = BytesStart::new(name).to_owned();
    if let Some(attribute) = attribute {
        start.push_attribute(attribute);
    }
    XmlNode::Empty(start)
}

fn set_empty_child(children: &mut Vec<XmlNode>, name: &str, attribute: Option<(&str, &str)>) {
    let local = name.rsplit(':').next().unwrap_or(name).as_bytes();
    if let Some(index) = children.iter().position(|node| is_element(node, local)) {
        children[index] = empty_element(name, attribute);
    } else {
        children.push(empty_element(name, attribute));
    }
}

fn set_run_font_size(nodes: &mut [XmlNode], half_points: &str) {
    for node in nodes {
        if is_element(node, b"r") {
            let XmlNode::Element { children, .. } = node else {
                continue;
            };
            let rpr_index = children.iter().position(|child| is_element(child, b"rPr"));
            let rpr = if let Some(index) = rpr_index {
                &mut children[index]
            } else {
                children.insert(0, empty_element("w:rPr", None));
                &mut children[0]
            };
            if let XmlNode::Element {
                children: properties,
                ..
            } = rpr
            {
                set_empty_child(properties, "w:sz", Some(("w:val", half_points)));
                set_empty_child(properties, "w:szCs", Some(("w:val", half_points)));
            }
        } else if let XmlNode::Element { children, .. } = node {
            set_run_font_size(children, half_points);
        }
    }
}

fn collect_matching_paragraphs_mut<'a>(
    nodes: &'a mut [XmlNode],
    output: &mut Vec<&'a mut XmlNode>,
) {
    for node in nodes {
        if is_element(node, b"p") {
            output.push(node);
        } else if let XmlNode::Element { children, .. } = node {
            collect_matching_paragraphs_mut(children, output);
        }
    }
}

fn format_number(value: f64) -> String {
    let raw = format!("{:.2}", crate::formatting::python_round(value, 2));
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, "00"));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{grouped}.{fraction}")
}

fn apply_replacements(
    order: &OrderDocumentData,
    client: &ClientDocumentData,
    total: f64,
    city: &str,
) -> Vec<(String, String)> {
    let (total_ru, total_en) = crate::formatting::money_words(total);
    let mut replacements = vec![
        (
            "{{CONTRACT_NUMBER}}".into(),
            order.contract_number.trim().into(),
        ),
        (
            "{{CONTRACT_DATE_RU}}".into(),
            crate::formatting::format_date_ru(&order.contract_date),
        ),
        (
            "{{CONTRACT_DATE_RU_HEADER}}".into(),
            crate::formatting::format_date_ru_contract(&order.contract_date),
        ),
        (
            "{{CONTRACT_DATE_EN_HEADER}}".into(),
            crate::formatting::format_date_en_contract(&order.contract_date),
        ),
        ("{{TOTAL_AMOUNT_RU}}".into(), total_ru),
        (
            "{{TOTAL_AMOUNT_EN}}".into(),
            format!("{} USD ({total_en})", format_number(total)),
        ),
        (
            "{{TOTAL_NUM_RU}}".into(),
            format_number(total).replace(',', " ").replace('.', ","),
        ),
        ("{{TOTAL_NUM_EN}}".into(), format_number(total)),
        ("{{CITY_RU}}".into(), city.into()),
        ("{{CITY_EN}}".into(), city.into()),
        ("{{CLIENT_NAME_RU}}".into(), client.name_ru.clone()),
        ("{{CLIENT_NAME_EN}}".into(), client.name_en.clone()),
        ("{{CLIENT_ADDRESS_RU}}".into(), client.address_ru.clone()),
        ("{{CLIENT_ADDRESS_EN}}".into(), client.address_en.clone()),
        ("{{CLIENT_BIN_RU}}".into(), client.bin_ru.clone()),
        ("{{CLIENT_BIN_EN}}".into(), client.bin_en.clone()),
    ];
    for (token, value) in [
        ("{{CLIENT_BANK_RU_", &client.bank_ru),
        ("{{CLIENT_BANK_EN_", &client.bank_en),
    ] {
        let lines = value
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>();
        for index in 0..3 {
            replacements.push((
                format!("{token}{}{}", index + 1, "}}"),
                lines.get(index).copied().unwrap_or("").to_owned(),
            ));
        }
    }
    replacements.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
    replacements
}

pub fn generate_contract(
    template: &Path,
    order: &OrderDocumentData,
    items: &[DocumentItem],
    client: &ClientDocumentData,
    output: &Path,
) -> Result<()> {
    let total =
        crate::formatting::python_round(items.iter().map(|item| item.total_price_usd).sum(), 2);
    let city = {
        let value = order.delivery_city.trim();
        if value.is_empty() {
            "Уральск"
        } else {
            value
        }
    };
    let replacements = apply_replacements(order, client, total, city);
    let mut source = zip::ZipArchive::new(File::open(template).map_err(|_| docx_error())?)
        .map_err(|_| docx_error())?;
    let mut writer = zip::ZipWriter::new(File::create(output).map_err(|_| docx_error())?);
    for index in 0..source.len() {
        let mut entry = source.by_index(index).map_err(|_| docx_error())?;
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|_| docx_error())?;
        let is_word_xml = name == "word/document.xml"
            || name.starts_with("word/header") && name.ends_with(".xml")
            || name.starts_with("word/footer") && name.ends_with(".xml");
        let bytes = if is_word_xml {
            let mut nodes = parse_xml(&bytes)?;
            replace_paragraphs(&mut nodes, &replacements);
            if name == "word/document.xml" {
                let sum = crate::formatting::python_round(
                    items.iter().map(|item| item.total_price_usd).sum(),
                    2,
                );
                fill_appendix(&mut nodes, items, sum)?;
                compact_contract_header(&mut nodes);
            }
            let mut xml_writer = Writer::new(Vec::new());
            write_nodes(&nodes, &mut xml_writer)?;
            xml_writer.into_inner()
        } else {
            bytes
        };
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .map_err(|_| docx_error())?;
        writer.write_all(&bytes).map_err(|_| docx_error())?;
    }
    writer.finish().map_err(|_| docx_error())?;
    Ok(())
}
