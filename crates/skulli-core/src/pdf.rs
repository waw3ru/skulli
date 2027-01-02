use crate::academics::{get_report_card, list_report_cards_for_class, ReportCardView};
use crate::auth::UserDto;
use crate::error::{CoreError, CoreResult};
use crate::fees::{get_receipt, ReceiptView};
use chrono::NaiveDate;
use printpdf::{BuiltinFont, Color, Mm, PdfDocument, Polygon, Rgb};
use rusqlite::Connection;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '·' => out.push('-'),
            _ => out.push(ch),
        }
    }
    out.trim_end_matches(|c| c == '.' || c == ' ').to_string()
}

fn fmt_money(minor: i64, sym: &str, dec: usize) -> String {
    format!("{sym}{:.dec$}", minor as f64 / 100.0)
}

fn draw_rect(
    layer: &printpdf::PdfLayerReference,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    g: f32,
    b: f32,
) {
    layer.set_fill_color(Color::Rgb(Rgb::new(r, g, b, None)));
    let poly = Polygon {
        rings: vec![vec![
            (printpdf::Point::new(Mm(x), Mm(y)), false),
            (printpdf::Point::new(Mm(x + w), Mm(y)), false),
            (printpdf::Point::new(Mm(x + w), Mm(y + h)), false),
            (printpdf::Point::new(Mm(x), Mm(y + h)), false),
        ]],
        mode: printpdf::path::PaintMode::Fill,
        winding_order: printpdf::path::WindingOrder::NonZero,
    };
    layer.add_polygon(poly);
}

fn draw_line(
    layer: &printpdf::PdfLayerReference,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    r: f32,
    g: f32,
    b: f32,
) {
    layer.set_outline_color(Color::Rgb(Rgb::new(r, g, b, None)));
    layer.set_outline_thickness(0.5);
    let line = printpdf::Line {
        points: vec![
            (printpdf::Point::new(Mm(x1), Mm(y1)), false),
            (printpdf::Point::new(Mm(x2), Mm(y2)), false),
        ],
        is_closed: false,
    };
    layer.add_line(line);
}

pub fn render_report_card_pdf(rc: &ReportCardView, dest_path: &Path) -> CoreResult<()> {
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let title = format!("{} - {} Report Card", rc.full_name, rc.term_name);
    let (doc, page1, layer1) = PdfDocument::new(&title, Mm(210.0), Mm(297.0), "Report Card");
    let layer = doc.get_page(page1).get_layer(layer1);

    let font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
    let font_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

    // Header banner (plum #3E2353)
    draw_rect(&layer, 0.0, 260.0, 210.0, 37.0, 0.243, 0.137, 0.325);
    layer.set_fill_color(Color::Rgb(Rgb::new(1.0, 1.0, 1.0, None)));
    layer.use_text(&rc.school_name.to_uppercase(), 16.0, Mm(16.0), Mm(283.0), &font_bold);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.941, 0.655, 0.455, None)));
    layer.use_text(
        &format!("{} REPORT · {}", rc.term_name.to_uppercase(), rc.year_label),
        10.0,
        Mm(16.0),
        Mm(275.0),
        &font_bold,
    );
    layer.set_fill_color(Color::Rgb(Rgb::new(0.88, 0.84, 0.92, None)));
    layer.use_text(
        &format!("{} · {}", rc.school_address, rc.school_contact),
        8.5,
        Mm(16.0),
        Mm(267.0),
        &font,
    );

    if rc.demo_mode {
        layer.set_fill_color(Color::Rgb(Rgb::new(0.784, 0.408, 0.173, None)));
        layer.use_text("SAMPLE DATA", 10.0, Mm(162.0), Mm(283.0), &font_bold);
    }

    // Learner block
    layer.set_fill_color(Color::Rgb(Rgb::new(0.165, 0.122, 0.2, None)));
    layer.use_text(&rc.full_name, 16.0, Mm(16.0), Mm(246.0), &font_bold);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.42, 0.36, 0.47, None)));
    layer.use_text(
        &format!(
            "{} · Class teacher: {} · Learner No: {}",
            rc.class_label, rc.teacher_name, rc.learner_no
        ),
        9.5,
        Mm(16.0),
        Mm(239.0),
        &font,
    );
    layer.use_text(
        &format!(
            "Guardian: {} · {} · {}",
            rc.guardian_name, rc.guardian_phone, rc.guardian_email
        ),
        8.5,
        Mm(16.0),
        Mm(233.0),
        &font,
    );

    // Position badge
    if let Some(pos) = rc.position {
        draw_rect(&layer, 156.0, 236.0, 38.0, 16.0, 0.984, 0.89, 0.816);
        layer.set_fill_color(Color::Rgb(Rgb::new(0.639, 0.322, 0.122, None)));
        layer.use_text("POSITION", 7.0, Mm(160.0), Mm(247.0), &font_bold);
        layer.use_text(&format!("{pos} of {}", rc.class_size), 11.0, Mm(160.0), Mm(240.0), &font_bold);
    }

    // Subject marks table header
    let mut y = 216.0f32;
    draw_rect(&layer, 16.0, y, 178.0, 8.0, 0.965, 0.949, 0.973);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.169, 0.09, 0.251, None)));
    layer.use_text("Subject", 9.0, Mm(19.0), Mm(y + 2.5), &font_bold);
    layer.use_text("Mark", 9.0, Mm(96.0), Mm(y + 2.5), &font_bold);
    layer.use_text("Grade", 9.0, Mm(118.0), Mm(y + 2.5), &font_bold);
    layer.use_text("Class Avg", 9.0, Mm(140.0), Mm(y + 2.5), &font_bold);
    layer.use_text(
        rc.prev_term_name
            .as_deref()
            .map(|p| format!("vs {p}"))
            .unwrap_or_else(|| "vs Prev".into())
            .as_str(),
        9.0,
        Mm(168.0),
        Mm(y + 2.5),
        &font_bold,
    );

    y -= 8.0;
    for s in &rc.subjects {
        layer.set_fill_color(Color::Rgb(Rgb::new(0.165, 0.122, 0.2, None)));
        layer.use_text(&s.subject_name, 9.5, Mm(19.0), Mm(y + 2.0), &font);
        if let Some(m) = s.mark {
            layer.use_text(&format!("{m}"), 9.5, Mm(97.0), Mm(y + 2.0), &font_bold);
        } else {
            layer.use_text("-", 9.5, Mm(97.0), Mm(y + 2.0), &font);
        }
        layer.use_text(
            s.grade_band.as_deref().unwrap_or("-"),
            9.5,
            Mm(120.0),
            Mm(y + 2.0),
            &font_bold,
        );
        layer.use_text(
            &s.class_average
                .map(|a| format!("{a:.1}"))
                .unwrap_or_else(|| "-".into()),
            9.5,
            Mm(142.0),
            Mm(y + 2.0),
            &font,
        );
        let chg_txt = match s.change {
            Some(c) if c > 0 => format!("+{c}"),
            Some(c) if c < 0 => format!("{c}"),
            Some(_) => "=".into(),
            None => "-".into(),
        };
        layer.use_text(&chg_txt, 9.5, Mm(170.0), Mm(y + 2.0), &font);
        draw_line(&layer, 16.0, y, 194.0, y, 0.90, 0.87, 0.93);
        y -= 8.0;
    }

    // Summary cards
    let card_y = (y - 26.0).max(95.0);
    draw_rect(&layer, 16.0, card_y, 56.0, 22.0, 0.965, 0.949, 0.973);
    draw_rect(&layer, 77.0, card_y, 56.0, 22.0, 0.965, 0.949, 0.973);
    draw_rect(&layer, 138.0, card_y, 56.0, 22.0, 0.965, 0.949, 0.973);

    layer.set_fill_color(Color::Rgb(Rgb::new(0.478, 0.435, 0.502, None)));
    layer.use_text("TERM AVERAGE", 7.5, Mm(20.0), Mm(card_y + 15.5), &font_bold);
    layer.use_text("ATTENDANCE", 7.5, Mm(81.0), Mm(card_y + 15.5), &font_bold);
    layer.use_text("FEES", 7.5, Mm(142.0), Mm(card_y + 15.5), &font_bold);

    layer.set_fill_color(Color::Rgb(Rgb::new(0.169, 0.09, 0.251, None)));
    layer.use_text(
        &rc.term_average
            .map(|a| format!("{a:.1}%"))
            .unwrap_or_else(|| "-".into()),
        13.0,
        Mm(20.0),
        Mm(card_y + 8.0),
        &font_bold,
    );
    layer.use_text(
        &format!("{} / {} days", rc.days_present, rc.registers_taken),
        11.0,
        Mm(81.0),
        Mm(card_y + 8.5),
        &font_bold,
    );
    let fee_line = if !rc.use_fees {
        "N/A".to_string()
    } else if rc.balance_minor <= 0 {
        "Paid".to_string()
    } else {
        fmt_money(rc.balance_minor, &rc.currency_symbol, rc.currency_decimals)
    };
    layer.use_text(&fee_line, 12.0, Mm(142.0), Mm(card_y + 8.0), &font_bold);

    layer.set_fill_color(Color::Rgb(Rgb::new(0.42, 0.36, 0.47, None)));
    if let Some(pa) = rc.prev_term_average {
        layer.use_text(
            &format!(
                "{}: {pa:.1}%",
                rc.prev_term_name.as_deref().unwrap_or("Prev")
            ),
            7.5,
            Mm(20.0),
            Mm(card_y + 3.0),
            &font,
        );
    }
    if let Some(att) = rc.attendance_pct {
        layer.use_text(
            &format!("{:.1}% · {} absent · {} late", att * 100.0, rc.days_absent, rc.days_late),
            7.2,
            Mm(81.0),
            Mm(card_y + 3.0),
            &font,
        );
    }
    if rc.use_fees && rc.billed_minor > 0 {
        layer.use_text(
            &format!(
                "Billed {}",
                fmt_money(rc.billed_minor, &rc.currency_symbol, rc.currency_decimals)
            ),
            7.5,
            Mm(142.0),
            Mm(card_y + 3.0),
            &font,
        );
    }

    // Comments
    let com_y = card_y - 12.0;
    layer.set_fill_color(Color::Rgb(Rgb::new(0.169, 0.09, 0.251, None)));
    layer.use_text("Class teacher's comment", 9.0, Mm(16.0), Mm(com_y), &font_bold);
    draw_rect(&layer, 16.0, com_y - 22.0, 178.0, 19.0, 0.985, 0.98, 0.99);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.2, 0.16, 0.24, None)));
    layer.use_text(
        &rc.teacher_comment.chars().take(110).collect::<String>(),
        9.0,
        Mm(19.0),
        Mm(com_y - 10.0),
        &font,
    );

    let pcom_y = com_y - 31.0;
    layer.set_fill_color(Color::Rgb(Rgb::new(0.169, 0.09, 0.251, None)));
    layer.use_text("Principal's comment", 9.0, Mm(16.0), Mm(pcom_y), &font_bold);
    draw_rect(&layer, 16.0, pcom_y - 22.0, 178.0, 19.0, 0.985, 0.98, 0.99);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.2, 0.16, 0.24, None)));
    layer.use_text(
        &rc.principal_comment.chars().take(110).collect::<String>(),
        9.0,
        Mm(19.0),
        Mm(pcom_y - 10.0),
        &font,
    );

    // Signatures
    let sig_y = 24.0;
    draw_line(&layer, 16.0, sig_y, 70.0, sig_y, 0.4, 0.35, 0.45);
    draw_line(&layer, 82.0, sig_y, 136.0, sig_y, 0.4, 0.35, 0.45);
    draw_line(&layer, 148.0, sig_y, 194.0, sig_y, 0.4, 0.35, 0.45);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.42, 0.36, 0.47, None)));
    layer.use_text("Class teacher", 8.0, Mm(16.0), Mm(sig_y - 4.5), &font);
    layer.use_text("Principal", 8.0, Mm(82.0), Mm(sig_y - 4.5), &font);
    layer.use_text(&format!("Date: {}", rc.as_of_date), 8.0, Mm(148.0), Mm(sig_y - 4.5), &font);

    let file = File::create(dest_path)?;
    doc.save(&mut BufWriter::new(file))
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
    Ok(())
}

pub fn export_report_card_pdf(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    learner_id: i64,
    term_id: i64,
    dest_path: &Path,
) -> CoreResult<String> {
    let rc = get_report_card(conn, actor, today, learner_id, term_id)?;
    render_report_card_pdf(&rc, dest_path)?;
    Ok(dest_path.display().to_string())
}

pub fn export_class_report_cards_pdf(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
    dest_dir: &Path,
) -> CoreResult<Vec<String>> {
    std::fs::create_dir_all(dest_dir)?;
    let list = list_report_cards_for_class(conn, actor, today, class_id, term_id)?;
    let mut paths = Vec::with_capacity(list.len());
    for item in list {
        let rc = get_report_card(conn, actor, today, item.learner_id, term_id)?;
        let fname = format!(
            "{}.pdf",
            sanitize_filename(&format!("{} {} - {}", rc.class_code, rc.term_name, rc.full_name))
        );
        let p = dest_dir.join(fname);
        render_report_card_pdf(&rc, &p)?;
        paths.push(p.display().to_string());
    }
    Ok(paths)
}

pub fn render_receipt_pdf(r: &ReceiptView, dest_path: &Path) -> CoreResult<()> {
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let title = format!("Receipt {} - {}", r.receipt_no, r.learner_name);
    let (doc, page1, layer1) = PdfDocument::new(&title, Mm(210.0), Mm(148.0), "Receipt");
    let layer = doc.get_page(page1).get_layer(layer1);

    let font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
    let font_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

    // Header banner (plum #3E2353)
    draw_rect(&layer, 0.0, 118.0, 210.0, 30.0, 0.243, 0.137, 0.325);
    layer.set_fill_color(Color::Rgb(Rgb::new(1.0, 1.0, 1.0, None)));
    layer.use_text(&r.school_name.to_uppercase(), 14.0, Mm(14.0), Mm(136.0), &font_bold);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.941, 0.655, 0.455, None)));
    layer.use_text("FEE PAYMENT RECEIPT", 9.5, Mm(14.0), Mm(129.0), &font_bold);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.88, 0.84, 0.92, None)));
    layer.use_text(
        &format!("{} · {}", r.school_address, r.school_contact),
        8.0,
        Mm(14.0),
        Mm(123.0),
        &font,
    );

    if r.demo_mode {
        layer.set_fill_color(Color::Rgb(Rgb::new(0.941, 0.655, 0.455, None)));
        layer.use_text("SAMPLE DATA", 9.0, Mm(166.0), Mm(136.0), &font_bold);
    }

    // Stamp badge
    let (sr, sg, sb, tr, tg, tb) = match r.stamp.as_str() {
        "VOID" => (0.98, 0.86, 0.86, 0.65, 0.11, 0.11),
        "PAID" => (0.87, 0.95, 0.89, 0.13, 0.44, 0.22),
        _ => (0.984, 0.89, 0.816, 0.639, 0.322, 0.122),
    };
    draw_rect(&layer, 158.0, 96.0, 38.0, 12.0, sr, sg, sb);
    layer.set_fill_color(Color::Rgb(Rgb::new(tr, tg, tb, None)));
    layer.use_text(&r.stamp, 11.0, Mm(164.0), Mm(100.0), &font_bold);

    // Receipt meta
    layer.set_fill_color(Color::Rgb(Rgb::new(0.165, 0.122, 0.2, None)));
    layer.use_text(&format!("Receipt No: {}", r.receipt_no), 11.0, Mm(14.0), Mm(106.0), &font_bold);
    layer.use_text(&format!("Date: {}", r.payment_date), 9.5, Mm(14.0), Mm(99.0), &font);
    layer.use_text(&format!("Term: {}", r.term_name), 9.5, Mm(70.0), Mm(99.0), &font);

    layer.use_text(&format!("Learner: {} ({})", r.learner_name, r.learner_no), 10.0, Mm(14.0), Mm(89.0), &font_bold);
    layer.use_text(&format!("Class: {}", r.class_code), 9.5, Mm(14.0), Mm(82.0), &font);
    layer.use_text(&format!("Method: {}", r.method_name), 9.5, Mm(70.0), Mm(82.0), &font);
    if !r.reference.is_empty() {
        layer.use_text(&format!("Ref: {}", r.reference), 9.5, Mm(126.0), Mm(82.0), &font);
    }
    if !r.paid_by.is_empty() {
        layer.use_text(&format!("Paid by: {}", r.paid_by), 9.0, Mm(14.0), Mm(75.0), &font);
    }

    // Breakdown table
    let mut y = 62.0f32;
    draw_rect(&layer, 14.0, y, 182.0, 8.0, 0.965, 0.949, 0.973);
    layer.set_fill_color(Color::Rgb(Rgb::new(0.169, 0.09, 0.251, None)));
    layer.use_text("Description", 9.0, Mm(17.0), Mm(y + 2.5), &font_bold);
    layer.use_text("Amount", 9.0, Mm(162.0), Mm(y + 2.5), &font_bold);

    let sym = &r.currency_symbol;
    let dec = r.currency_decimals;
    let rows = [
        ("Term fees billed", fmt_money(r.term_billed_minor, sym, dec), false),
        ("Paid before this receipt", fmt_money(r.paid_before_minor, sym, dec), false),
        ("Amount paid now", fmt_money(r.amount_minor, sym, dec), true),
        (
            if r.credit_minor > 0 { "Credit balance" } else { "Remaining balance" },
            fmt_money(if r.credit_minor > 0 { r.credit_minor } else { r.balance_after_minor }, sym, dec),
            true,
        ),
    ];

    for (label, amt, bold) in rows {
        y -= 8.0;
        let f = if bold { &font_bold } else { &font };
        layer.set_fill_color(Color::Rgb(Rgb::new(0.165, 0.122, 0.2, None)));
        layer.use_text(label, 9.5, Mm(17.0), Mm(y + 2.0), f);
        layer.use_text(&amt, 9.5, Mm(162.0), Mm(y + 2.0), f);
        draw_line(&layer, 14.0, y, 196.0, y, 0.90, 0.87, 0.93);
    }

    if let Some(reason) = &r.void_reason {
        if r.is_voided {
            layer.set_fill_color(Color::Rgb(Rgb::new(0.65, 0.11, 0.11, None)));
            layer.use_text(&format!("VOIDED REASON: {reason}"), 9.0, Mm(14.0), Mm(18.0), &font_bold);
        }
    }

    layer.set_fill_color(Color::Rgb(Rgb::new(0.45, 0.4, 0.5, None)));
    layer.use_text("Thank you. Keep this receipt for your records.", 8.0, Mm(14.0), Mm(10.0), &font);
    layer.use_text("Authorised signature: _____________________", 8.0, Mm(126.0), Mm(10.0), &font);

    let file = File::create(dest_path)?;
    doc.save(&mut BufWriter::new(file))
        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
    Ok(())
}

pub fn export_receipt_pdf(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    payment_id: i64,
    dest_path: &Path,
) -> CoreResult<String> {
    let r = get_receipt(conn, actor, today, payment_id)?;
    render_receipt_pdf(&r, dest_path)?;
    Ok(dest_path.display().to_string())
}
