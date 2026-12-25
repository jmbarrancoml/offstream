//! The words that the system draws and not the window: the menus, the notices and the question before quitting.
//! The rest are in `src/text`.

pub struct Words {
    pub about: &'static str,
    pub settings: &'static str,
    pub services: &'static str,
    pub hide: &'static str,
    pub hide_others: &'static str,
    pub show_all: &'static str,
    pub quit: &'static str,
    pub edit: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub cut: &'static str,
    pub copy: &'static str,
    pub paste: &'static str,
    pub select_all: &'static str,
    pub view: &'static str,
    pub downloads: &'static str,
    pub library: &'static str,
    pub following: &'static str,
    pub fullscreen: &'static str,
    pub window: &'static str,
    pub minimize: &'static str,
    pub zoom: &'static str,
    pub close: &'static str,
    pub nothing: &'static str,
    pub one: &'static str,
    pub many: &'static str,
    pub take_copied: &'static str,
    pub pause_all: &'static str,
    pub resume_all: &'static str,
    pub show: &'static str,
    pub finished: &'static str,
    pub quit_title: &'static str,
    pub quit_text: &'static str,
    pub stay: &'static str,
}

static EN: Words = Words {
    about: "About",
    settings: "Settings…",
    services: "Services",
    hide: "Hide",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit",
    edit: "Edit",
    undo: "Undo",
    redo: "Redo",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    view: "View",
    downloads: "Downloads",
    library: "Library",
    following: "Following",
    fullscreen: "Enter Full Screen",
    window: "Window",
    minimize: "Minimize",
    zoom: "Zoom",
    close: "Close Window",
    nothing: "Nothing downloading",
    one: "download",
    many: "downloads",
    take_copied: "Download the copied link",
    pause_all: "Pause all",
    resume_all: "Resume all",
    show: "Open the app",
    finished: "Download finished",
    quit_title: "Quit with downloads in progress?",
    quit_text: "They stop now and resume the next time you open the app.",
    stay: "Keep downloading",
};

static ES: Words = Words {
    about: "Acerca de",
    settings: "Ajustes…",
    services: "Servicios",
    hide: "Ocultar",
    hide_others: "Ocultar otros",
    show_all: "Mostrar todo",
    quit: "Salir de",
    edit: "Edición",
    undo: "Deshacer",
    redo: "Rehacer",
    cut: "Cortar",
    copy: "Copiar",
    paste: "Pegar",
    select_all: "Seleccionar todo",
    view: "Visualización",
    downloads: "Descargas",
    library: "Biblioteca",
    following: "Seguidos",
    fullscreen: "Usar pantalla completa",
    window: "Ventana",
    minimize: "Minimizar",
    zoom: "Zoom",
    close: "Cerrar ventana",
    nothing: "Ninguna descarga en marcha",
    one: "descarga",
    many: "descargas",
    take_copied: "Descargar el enlace copiado",
    pause_all: "Pausar todo",
    resume_all: "Reanudar todo",
    show: "Abrir la app",
    finished: "Descarga terminada",
    quit_title: "¿Salir con descargas en marcha?",
    quit_text: "Se paran ahora y se reanudan la próxima vez que abras la app.",
    stay: "Seguir descargando",
};

/// The words for a language of the settings, where "system" is the one of the computer.
pub fn of(language: &str) -> &'static Words {
    let language = if language == "system" { sys_locale::get_locale().unwrap_or_default() } else { language.into() };
    if language.starts_with("es") { &ES } else { &EN }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_speak_the_language_you_chose() {
        assert_eq!((of("es").edit, of("en").edit, of("fr").edit), ("Edición", "Edit", "Edit"));
    }
}
