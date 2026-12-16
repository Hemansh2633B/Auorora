//! Appearance choices only stage ordinary profile fields. Save remains a
//! revision-checked Settings1 transaction; no shell restart or system writes.
use super::Page;
use aurora_core::appearance::Landscape;
use gtk::{gdk, gio, glib, prelude::*};
use std::rc::Rc;

pub(super) fn wallpaper(row: &gtk::Box, entry: &gtk::Entry) {
    entry.set_editable(false);
    entry.set_placeholder_text(Some("Session artwork"));
    entry.set_hexpand(true);
    entry.set_halign(gtk::Align::Fill);
    let buttons = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .build();
    row.append(&buttons);
    let note = gtk::Label::builder().wrap(true).xalign(0.).build();
    row.append(&note);
    let preview = gtk::Picture::new();
    preview.set_size_request(180, 96);
    preview.set_can_shrink(true);
    preview.set_halign(gtk::Align::Start);
    preview.set_visible(false);
    row.append(&preview);
    let hint = note.clone();
    let picture = preview.clone();
    entry.connect_changed(move |e| {
        picture.set_visible(false);
        let key=e.text();
        hint.set_text(if let Some(scene)=Landscape::named(&key){scene.title()}else{match key.as_str(){"solid"=>"Use the Background color on every output.",""=>"Use the artwork selected at login.",_=>"Personal photo. If the file becomes unavailable the desktop uses the Background color."}});
    });
    for scene in Landscape::ALL {
        let b = gtk::Button::new();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        if let Some(p) = aurora_shell_common::wallpaper::landscape(scene, 128) {
            card.append(&gtk::Picture::for_paintable(&gdk::Texture::for_pixbuf(&p)));
        }
        card.append(&gtk::Label::new(Some(scene.title())));
        b.set_child(Some(&card));
        b.update_property(&[gtk::accessible::Property::Label(scene.title())]);
        let e = entry.clone();
        b.connect_clicked(move |_| e.set_text(scene.key()));
        buttons.insert(&b, -1);
    }
    for (title, value) in [("Session artwork", ""), ("Solid color", "solid")] {
        let b = gtk::Button::with_label(title);
        let e = entry.clone();
        b.connect_clicked(move |_| e.set_text(value));
        buttons.insert(&b, -1);
    }
    let choose = gtk::Button::with_label("Choose photo…");
    buttons.insert(&choose, -1);
    let e = entry.clone();
    choose.connect_clicked(move |button| {
        let Some(window) = button.root().and_downcast::<gtk::Window>() else { return; };
        let (e, note, preview, button)=(e.clone(),note.clone(),preview.clone(),button.clone());
        button.set_sensitive(false);
        glib::spawn_future_local(async move {
            let previous=e.text();
            match choose_photo(&window).await {
                Ok(Some((key,image))) if e.text()==previous => {
                    e.set_text(&key);
                    preview.set_paintable(Some(&gdk::Texture::for_pixbuf(&image.pixbuf())));
                    preview.set_visible(true);
                    note.set_text("Photo selected. Save the profile to apply it.");
                }
                Err(())=>note.set_text("Could not use that photo. Choose a local JPEG or PNG (not a symlink), up to 32 MiB and 40 megapixels. Your selection was not changed."),
                _ => (),
            }
            button.set_sensitive(true);
        });
    });
}

async fn choose_photo(
    window: &gtk::Window,
) -> Result<Option<(String, aurora_shell_common::wallpaper::Image)>, ()> {
    let dialog = gtk::FileChooserDialog::new(
        Some("Choose desktop wallpaper"),
        Some(window),
        gtk::FileChooserAction::Open,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Use photo", gtk::ResponseType::Accept),
        ],
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("JPEG and PNG images"));
    for mime in ["image/jpeg", "image/png"] {
        filter.add_mime_type(mime);
    }
    dialog.add_filter(&filter);
    dialog.set_modal(true);
    let accepted = dialog.run_future().await == gtk::ResponseType::Accept;
    let path = dialog.file().and_then(|f| f.path());
    dialog.destroy();
    if !accepted {
        return Ok(None);
    }
    let path = path.ok_or(())?;
    gio::spawn_blocking(move || {
        let key = path.to_str().ok_or(())?.to_owned();
        if !path.is_absolute() || key.len() > 4096 || key.chars().any(char::is_control) {
            return Err(());
        }
        let image = aurora_shell_common::wallpaper::preview(&path).ok_or(())?;
        Ok(Some((key, image)))
    })
    .await
    .map_err(|_| ())?
}

pub(super) fn palettes(host: &gtk::Box, page: &Rc<Page>) {
    let group = gtk::Box::new(gtk::Orientation::Vertical, 4);
    host.prepend(&group);
    let title = gtk::Label::builder()
        .label("Desktop colors")
        .xalign(0.)
        .build();
    title.add_css_class("heading");
    group.append(&title);
    group.append(&gtk::Label::builder().label("Choose a starting palette, then adjust individual colors below. Your wallpaper, panels and shortcuts stay as they are.").xalign(0.).wrap(true).build());
    let choices = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .build();
    group.append(&choices);
    for (name, theme, accent, background) in [
        ("Pixel Night", "dark", 0x5147ce, 0x0b0d1f),
        ("Alpine Day", "light", 0x367461, 0xe6f1ec),
        ("Ember", "dark", 0xb76242, 0x261d24),
    ] {
        let button = gtk::Button::new();
        let contents = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let swatch = gtk::DrawingArea::new();
        swatch.set_content_width(96);
        swatch.set_content_height(30);
        swatch.set_draw_func(move |_, ctx, w, h| {
            for (x, width, c) in [(0., 0.72, background), (0.72, 0.28, accent)] {
                let v = |s: u32| f64::from((c >> s) & 255u32) / 255.;
                ctx.set_source_rgb(v(16), v(8), v(0));
                ctx.rectangle(x * f64::from(w), 0., width * f64::from(w), h.into());
                let _ = ctx.fill();
            }
        });
        contents.append(&swatch);
        contents.append(&gtk::Label::new(Some(name)));
        button.set_child(Some(&contents));
        button.update_property(&[gtk::accessible::Property::Label(name)]);
        let weak = Rc::downgrade(page);
        button.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                for field in &p.inputs {
                    field.stage_palette(theme, accent, background);
                }
                p.note.set_text(&format!(
                    "{name} palette selected. Save to apply, or reload to discard edits."
                ));
            }
        });
        choices.insert(&button, -1);
    }
}
