//! Every on-screen text of the music remote, per language.
//! Placeholders: `{where}` (output), `{status}`, `{build}`.

use kindle_ui::i18n::Lang;

pub struct Texts {
    pub title: &'static str,
    /// `{where}` = where the music plays.
    pub subtitle: &'static str,
    pub subtitle_offline: &'static str,
    /// `{where}`.
    pub grid_subtitle: &'static str,
    /// Name of the Kindle itself as an output.
    pub this_device: &'static str,
    pub back: &'static str,
    pub ha_disconnected: &'static str,
    pub playing: &'static str,
    pub paused: &'static str,
    /// `{status}` on `{where}`.
    pub band_detail: &'static str,
    pub local_playing: &'static str,
    pub not_a_player: &'static str,
    pub speaker_unavailable: &'static str,
    pub tap_cover: &'static str,
    pub offline_tile: &'static str,
    pub offline_tile_detail: &'static str,
    pub max_headphones: &'static str,
    pub volume: &'static str,
    /// `{build}`.
    pub footer: &'static str,
    pub sleeping: &'static str,
    pub wake_hint: &'static str,
    pub no_albums: &'static str,
}

const EN: Texts = Texts {
    title: "Music",
    subtitle: "Playing on {where}",
    subtitle_offline: "Offline: on the Kindle, no Internet",
    grid_subtitle: "Pick an album · playing on {where}",
    this_device: "the Kindle",
    back: "‹ Albums",
    ha_disconnected: "HA disconnected",
    playing: "Playing",
    paused: "Paused",
    band_detail: "{status} on {where}",
    local_playing: "The Kindle plays the offline album",
    not_a_player: "The Kindle is not a music player yet",
    speaker_unavailable: "The speaker does not answer",
    tap_cover: "Tap the cover to listen",
    offline_tile: "Here, offline",
    offline_tile_detail: "On the Kindle, no server needed",
    max_headphones: "Headphones at maximum",
    volume: "Volume out of 10",
    footer: "build {build} · power: sleep · Home: menu",
    sleeping: "Sleeping",
    wake_hint: "Press the power button to wake up",
    no_albums: "No album: add some in albums/list",
};

const FR: Texts = Texts {
    title: "Musique",
    subtitle: "On écoute sur {where}",
    subtitle_offline: "Hors ligne : sur la liseuse, sans Internet",
    grid_subtitle: "Choisis un album · on écoute sur {where}",
    this_device: "la liseuse",
    back: "‹ Albums",
    ha_disconnected: "HA déconnecté",
    playing: "En lecture",
    paused: "En pause",
    band_detail: "{status} sur {where}",
    local_playing: "La liseuse joue l'album hors ligne",
    not_a_player: "La liseuse n'est pas encore un lecteur de musique",
    speaker_unavailable: "L'enceinte ne répond pas",
    tap_cover: "Toucher la pochette pour écouter",
    offline_tile: "Ici, hors ligne",
    offline_tile_detail: "Sur la liseuse, sans serveur",
    max_headphones: "Maximum au casque",
    volume: "Volume sur 10",
    footer: "build {build} · marche/arrêt : veille · Accueil : menu",
    sleeping: "En veille",
    wake_hint: "Appuie sur le bouton marche/arrêt pour rallumer",
    no_albums: "Aucun album : ajoute-les dans albums/list",
};

// Speaker names cannot be declined: they always stand alone, after a colon or a dot.
const LT: Texts = Texts {
    title: "Muzika",
    subtitle: "Grotuvas: {where}",
    subtitle_offline: "Neprisijungus: iš Kindle, be interneto",
    grid_subtitle: "Pasirinkite albumą · grotuvas: {where}",
    this_device: "Kindle",
    back: "‹ Albumai",
    ha_disconnected: "HA atsijungė",
    playing: "Grojama",
    paused: "Pristabdyta",
    band_detail: "{status} · {where}",
    local_playing: "Kindle groja albumą neprisijungus",
    not_a_player: "Kindle dar nėra muzikos grotuvas",
    speaker_unavailable: "Kolonėlė neatsako",
    tap_cover: "Palieskite viršelį ir klausykitės",
    offline_tile: "Čia, neprisijungus",
    offline_tile_detail: "Iš Kindle, serverio nereikia",
    max_headphones: "Didžiausias ausinių garsumas",
    volume: "Garsumas iš 10",
    footer: "versija {build} · įjungimo mygtukas: miegas · Pradžia: meniu",
    sleeping: "Miega",
    wake_hint: "Paspauskite įjungimo mygtuką, kad pažadintumėte",
    no_albums: "Albumų nėra: įrašykite juos į albums/list",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN,
        Lang::Fr => &FR,
        Lang::Lt => &LT,
    }
}
