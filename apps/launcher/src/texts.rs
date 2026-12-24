//! Every on-screen text of the launcher, per language. Placeholders: `{build}`.

use kindle_ui::i18n::Lang;

pub struct Texts {
    pub title: &'static str,
    pub subtitle: &'static str,
    /// Footer, `{build}` = build number.
    pub footer: &'static str,
    /// Default tiles when `/mnt/us/kindle-ha/tiles` is missing: `app|Name|Detail|icon` per line.
    pub default_apps: &'static str,
}

const EN: Texts = Texts {
    title: "Kindle",
    subtitle: "What do you want to do?",
    footer: "build {build} · Home: back to the Kindle",
    default_apps: "music|Music|Albums, speakers, play here|note\n\
                   intercom|Intercom|Your voice on a speaker|mic\n\
                   home|Home|Heating, lights · landscape|house",
};

const FR: Texts = Texts {
    title: "Liseuse",
    subtitle: "Que veux-tu faire ?",
    footer: "build {build} · Accueil : rendre la main au Kindle",
    default_apps: "music|Musique|Albums, enceintes, lecture ici|note\n\
                   intercom|Interphone|Ta voix sur une enceinte|mic\n\
                   home|Maison|Chauffage, lumières · en paysage|house",
};

const LT: Texts = Texts {
    title: "Kindle",
    subtitle: "Ką norite daryti?",
    footer: "versija {build} · Pradžia: grįžti į Kindle",
    default_apps: "music|Muzika|Albumai, kolonėlės, klausyti čia|note\n\
                   intercom|Interkomas|Jūsų balsas kolonėlėje|mic\n\
                   home|Namai|Šildymas, šviesa · gulsčias|house",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN,
        Lang::Fr => &FR,
        Lang::Lt => &LT,
    }
}
