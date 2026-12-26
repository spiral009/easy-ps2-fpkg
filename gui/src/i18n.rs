//! Interface texts. One struct per language, so a missing text does not compile.

use std::path::PathBuf;

use crate::art::Slot;
use crate::convert::{Failure, Stage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lang {
    En,
    PtBr,
    Es,
    De,
    Tr,
    Ru,
    Zh,
    Ar,
}

pub struct Texts {
    pub app_title: &'static str,
    pub language: &'static str,
    pub light_theme: &'static str,
    pub dark_theme: &'static str,
    pub game: &'static str,
    pub drop_hint: &'static str,
    pub choose_game: &'static str,
    pub game_filter: &'static str,
    pub images: &'static str,
    pub images_hint: &'static str,
    icon: &'static str,
    background: &'static str,
    loading: &'static str,
    pub choose_image: &'static str,
    pub remove: &'static str,
    pub automatic: &'static str,
    pub image_filter: &'static str,
    pub save_to: &'static str,
    pub save_default: &'static str,
    pub change_folder: &'static str,
    pub advanced: &'static str,
    pub console_name: &'static str,
    pub emulator: &'static str,
    pub native_resolution: &'static str,
    pub download_cover: &'static str,
    pub builtin_converter: &'static str,
    pub external_converter: &'static str,
    pub other_exe: &'static str,
    pub use_builtin: &'static str,
    pub program_filter: &'static str,
    pub convert: &'static str,
    pub cancel: &'static str,
    step: &'static str,
    preparing: &'static str,
    reading: &'static str,
    building: &'static str,
    validating: &'static str,
    pub ready: &'static str,
    pub done: &'static str,
    pub show_in_folder: &'static str,
    pub failed: &'static str,
    pub cancelled: &'static str,
    pub details: &'static str,
    format: &'static str,
    game_missing: &'static str,
    no_output: &'static str,
    title_too_long: &'static str,
    converter_missing: &'static str,
    no_serial: &'static str,
    no_iso: &'static str,
    no_package: &'static str,
    bad_image: &'static str,
    old_converter: &'static str,
    stopped: &'static str,
    converter_failed: &'static str,
    input_path: &'static str,
    output_path: &'static str,
    create_output: &'static str,
    temp_dir: &'static str,
    output_access: &'static str,
    extract: &'static str,
    start: &'static str,
    wait: &'static str,
    read_result: &'static str,
    move_package: &'static str,
    prepare_images: &'static str,
}

impl Texts {
    pub fn step(&self, n: u8) -> String {
        self.step
            .replace("{n}", &n.to_string())
            .replace("{total}", &Stage::TOTAL.to_string())
    }

    pub fn stage(&self, stage: Stage) -> &'static str {
        match stage {
            Stage::Preparing => self.preparing,
            Stage::Reading => self.reading,
            Stage::Building => self.building,
            Stage::Validating => self.validating,
        }
    }

    pub fn slot(&self, slot: Slot) -> &'static str {
        match slot {
            Slot::Icon => self.icon,
            Slot::Background => self.background,
            Slot::Loading => self.loading,
        }
    }

    pub fn failure(&self, failure: Failure) -> &'static str {
        match failure {
            Failure::Format => self.format,
            Failure::GameMissing => self.game_missing,
            Failure::NoOutput => self.no_output,
            Failure::TitleTooLong => self.title_too_long,
            Failure::ConverterMissing => self.converter_missing,
            Failure::NoSerial => self.no_serial,
            Failure::NoIso => self.no_iso,
            Failure::NoPackage => self.no_package,
            Failure::BadImage => self.bad_image,
            Failure::OldConverter => self.old_converter,
            Failure::Stopped => self.stopped,
            Failure::ConverterFailed => self.converter_failed,
            Failure::InputPath => self.input_path,
            Failure::OutputPath => self.output_path,
            Failure::CreateOutput => self.create_output,
            Failure::TempDir => self.temp_dir,
            Failure::OutputAccess => self.output_access,
            Failure::Extract => self.extract,
            Failure::Start => self.start,
            Failure::Wait => self.wait,
            Failure::ReadResult => self.read_result,
            Failure::Move => self.move_package,
            Failure::PrepareImages => self.prepare_images,
        }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

fn preference_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ps2fpkg-gui").join("language"))
}

impl Lang {
    pub const ALL: [Lang; 8] = [
        Lang::En,
        Lang::PtBr,
        Lang::Es,
        Lang::De,
        Lang::Tr,
        Lang::Ru,
        Lang::Zh,
        Lang::Ar,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Tr => "tr",
            Lang::Ru => "ru",
            Lang::Zh => "zh",
            Lang::Ar => "ar",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::PtBr => "Português (Brasil)",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Tr => "Türkçe",
            Lang::Ru => "Русский",
            Lang::Zh => "中文",
            Lang::Ar => "العربية",
        }
    }

    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }

    /// Windows `LANGID`: the low 10 bits are the primary language.
    fn from_langid(id: u16) -> Lang {
        match id & 0x3ff {
            0x01 => Lang::Ar,
            0x04 => Lang::Zh,
            0x07 => Lang::De,
            0x0a => Lang::Es,
            0x16 => Lang::PtBr,
            0x19 => Lang::Ru,
            0x1f => Lang::Tr,
            _ => Lang::En,
        }
    }

    fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code.trim())
    }

    /// The language picked last time, or the language of Windows.
    pub fn preferred() -> Lang {
        preference_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|code| Lang::from_code(&code))
            // SAFETY: takes no arguments and only returns a number.
            .unwrap_or_else(|| Lang::from_langid(unsafe { GetUserDefaultUILanguage() }))
    }

    /// Failing to save only means the choice is asked again next time.
    pub fn remember(self) {
        if let Some(file) = preference_file()
            && let Some(folder) = file.parent()
            && std::fs::create_dir_all(folder).is_ok()
        {
            let _ = std::fs::write(file, self.code());
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::PtBr => &PT_BR,
            Lang::Es => &ES,
            Lang::De => &DE,
            Lang::Tr => &TR,
            Lang::Ru => &RU,
            Lang::Zh => &ZH,
            Lang::Ar => &AR,
        }
    }
}

const EN: Texts = Texts {
    app_title: "PS2 to fPKG",
    language: "Language",
    light_theme: "Use light theme",
    dark_theme: "Use dark theme",
    game: "Game",
    drop_hint: "Drag a file onto the window or choose one below.",
    choose_game: "Choose game",
    game_filter: "PS2 game",
    images: "Images (optional)",
    images_hint: "Any size: each image is resized for the console.",
    icon: "Square icon",
    background: "Background",
    loading: "Loading screen",
    choose_image: "Choose",
    remove: "Remove",
    automatic: "Automatic",
    image_filter: "Image",
    save_to: "Save to",
    save_default: "By default, the same folder as the game.",
    change_folder: "Change folder",
    advanced: "Advanced options",
    console_name: "Name on the console (empty = automatic)",
    emulator: "Emulator",
    native_resolution: "Original resolution (lighter)",
    download_cover: "Download the game cover",
    builtin_converter: "Built-in converter",
    external_converter: "External converter",
    other_exe: "Use another .exe",
    use_builtin: "Back to built-in",
    program_filter: "Program",
    convert: "Convert",
    cancel: "Cancel",
    step: "Step {n} of {total}",
    preparing: "Preparing the emulator",
    reading: "Reading the disc",
    building: "Building the package",
    validating: "Checking",
    ready: "Package ready",
    done: "Conversion finished and checked.",
    show_in_folder: "Show in folder",
    failed: "It did not work",
    cancelled: "Conversion cancelled. No files were left behind.",
    details: "Details",
    format: "Unsupported format.",
    game_missing: "The game file was not found.",
    no_output: "Choose the destination folder.",
    title_too_long: "The game name is longer than 127 characters.",
    converter_missing: "The chosen converter was not found.",
    no_serial: "No game code found (e.g. SLUS_209.32). Check that it is a PS2 disc.",
    no_iso: "There is no ISO file inside the archive.",
    no_package: "The converter did not create a package.",
    bad_image: "Could not read this image.",
    old_converter: "This converter does not accept a loading screen image.",
    stopped: "The conversion stopped unexpectedly.",
    converter_failed: "The converter ended with an error.",
    input_path: "Invalid game path.",
    output_path: "Invalid destination folder.",
    create_output: "Could not create the destination folder.",
    temp_dir: "Could not create the temporary folder.",
    output_access: "No permission to write in the destination folder.",
    extract: "Could not unpack the converter.",
    start: "Could not start the converter (the antivirus may have blocked it).",
    wait: "The converter stopped responding.",
    read_result: "Could not read the result.",
    move_package: "Could not move the package to the destination.",
    prepare_images: "Could not prepare the images.",
};

const PT_BR: Texts = Texts {
    app_title: "PS2 para fPKG",
    language: "Idioma",
    light_theme: "Usar tema claro",
    dark_theme: "Usar tema escuro",
    game: "Jogo",
    drop_hint: "Arraste o arquivo para a janela ou escolha abaixo.",
    choose_game: "Escolher jogo",
    game_filter: "Jogo de PS2",
    images: "Imagens (opcional)",
    images_hint: "Qualquer tamanho: cada imagem é ajustada para o console.",
    icon: "Ícone quadrado",
    background: "Capa de fundo",
    loading: "Capa de carregamento",
    choose_image: "Escolher",
    remove: "Remover",
    automatic: "Automática",
    image_filter: "Imagem",
    save_to: "Salvar em",
    save_default: "Por padrão, a mesma pasta do jogo.",
    change_folder: "Alterar pasta",
    advanced: "Opções avançadas",
    console_name: "Nome no console (vazio = automático)",
    emulator: "Emulador",
    native_resolution: "Resolução original (mais leve)",
    download_cover: "Baixar a capa do jogo",
    builtin_converter: "Conversor embutido",
    external_converter: "Conversor externo",
    other_exe: "Usar outro .exe",
    use_builtin: "Voltar ao embutido",
    program_filter: "Programa",
    convert: "Converter",
    cancel: "Cancelar",
    step: "Etapa {n} de {total}",
    preparing: "Preparando o emulador",
    reading: "Lendo o disco",
    building: "Montando o pacote",
    validating: "Validando",
    ready: "Pacote pronto",
    done: "Conversão concluída e validada.",
    show_in_folder: "Mostrar na pasta",
    failed: "Não deu certo",
    cancelled: "Conversão cancelada. Nenhum arquivo foi deixado para trás.",
    details: "Detalhes",
    format: "Formato não aceito.",
    game_missing: "O arquivo do jogo não foi encontrado.",
    no_output: "Escolha a pasta de destino.",
    title_too_long: "O nome do jogo passa de 127 caracteres.",
    converter_missing: "O conversor escolhido não foi encontrado.",
    no_serial: "Não encontrei o código do jogo (ex.: SLUS_209.32). Confirme se é um disco de PS2.",
    no_iso: "Não há nenhum arquivo ISO dentro do compactado.",
    no_package: "O conversor não gerou nenhum pacote.",
    bad_image: "Não foi possível ler essa imagem.",
    old_converter: "Esse conversor não aceita capa de carregamento.",
    stopped: "A conversão parou de forma inesperada.",
    converter_failed: "O conversor terminou com erro.",
    input_path: "Caminho do jogo inválido.",
    output_path: "Pasta de destino inválida.",
    create_output: "Não foi possível criar a pasta de destino.",
    temp_dir: "Não foi possível criar a pasta temporária.",
    output_access: "Sem permissão de escrita na pasta de destino.",
    extract: "Não foi possível extrair o conversor.",
    start: "Não foi possível iniciar o conversor (o antivírus pode ter bloqueado).",
    wait: "O conversor parou de responder.",
    read_result: "Não foi possível ler o resultado.",
    move_package: "Não foi possível mover o pacote para o destino.",
    prepare_images: "Não foi possível preparar as imagens.",
};

const ES: Texts = Texts {
    app_title: "PS2 a fPKG",
    language: "Idioma",
    light_theme: "Usar tema claro",
    dark_theme: "Usar tema oscuro",
    game: "Juego",
    drop_hint: "Arrastra un archivo a la ventana o elígelo abajo.",
    choose_game: "Elegir juego",
    game_filter: "Juego de PS2",
    images: "Imágenes (opcional)",
    images_hint: "Cualquier tamaño: cada imagen se ajusta para la consola.",
    icon: "Icono cuadrado",
    background: "Imagen de fondo",
    loading: "Pantalla de carga",
    choose_image: "Elegir",
    remove: "Quitar",
    automatic: "Automática",
    image_filter: "Imagen",
    save_to: "Guardar en",
    save_default: "Por defecto, la misma carpeta del juego.",
    change_folder: "Cambiar carpeta",
    advanced: "Opciones avanzadas",
    console_name: "Nombre en la consola (vacío = automático)",
    emulator: "Emulador",
    native_resolution: "Resolución original (más ligera)",
    download_cover: "Descargar la portada del juego",
    builtin_converter: "Conversor integrado",
    external_converter: "Conversor externo",
    other_exe: "Usar otro .exe",
    use_builtin: "Volver al integrado",
    program_filter: "Programa",
    convert: "Convertir",
    cancel: "Cancelar",
    step: "Paso {n} de {total}",
    preparing: "Preparando el emulador",
    reading: "Leyendo el disco",
    building: "Creando el paquete",
    validating: "Verificando",
    ready: "Paquete listo",
    done: "Conversión terminada y verificada.",
    show_in_folder: "Mostrar en la carpeta",
    failed: "No funcionó",
    cancelled: "Conversión cancelada. No quedó ningún archivo.",
    details: "Detalles",
    format: "Formato no admitido.",
    game_missing: "No se encontró el archivo del juego.",
    no_output: "Elige la carpeta de destino.",
    title_too_long: "El nombre del juego supera los 127 caracteres.",
    converter_missing: "No se encontró el conversor elegido.",
    no_serial: "No encontré el código del juego (p. ej. SLUS_209.32). Comprueba que sea un disco de PS2.",
    no_iso: "No hay ningún archivo ISO dentro del comprimido.",
    no_package: "El conversor no creó ningún paquete.",
    bad_image: "No se pudo leer esta imagen.",
    old_converter: "Este conversor no admite pantalla de carga.",
    stopped: "La conversión se detuvo de forma inesperada.",
    converter_failed: "El conversor terminó con un error.",
    input_path: "Ruta del juego no válida.",
    output_path: "Carpeta de destino no válida.",
    create_output: "No se pudo crear la carpeta de destino.",
    temp_dir: "No se pudo crear la carpeta temporal.",
    output_access: "Sin permiso para escribir en la carpeta de destino.",
    extract: "No se pudo extraer el conversor.",
    start: "No se pudo iniciar el conversor (puede que el antivirus lo haya bloqueado).",
    wait: "El conversor dejó de responder.",
    read_result: "No se pudo leer el resultado.",
    move_package: "No se pudo mover el paquete al destino.",
    prepare_images: "No se pudieron preparar las imágenes.",
};

const DE: Texts = Texts {
    app_title: "PS2 zu fPKG",
    language: "Sprache",
    light_theme: "Helles Design verwenden",
    dark_theme: "Dunkles Design verwenden",
    game: "Spiel",
    drop_hint: "Datei ins Fenster ziehen oder unten auswählen.",
    choose_game: "Spiel wählen",
    game_filter: "PS2-Spiel",
    images: "Bilder (optional)",
    images_hint: "Beliebige Größe: Jedes Bild wird für die Konsole angepasst.",
    icon: "Quadratisches Symbol",
    background: "Hintergrundbild",
    loading: "Ladebildschirm",
    choose_image: "Wählen",
    remove: "Entfernen",
    automatic: "Automatisch",
    image_filter: "Bild",
    save_to: "Speichern in",
    save_default: "Standardmäßig im Ordner des Spiels.",
    change_folder: "Ordner ändern",
    advanced: "Erweiterte Optionen",
    console_name: "Name auf der Konsole (leer = automatisch)",
    emulator: "Emulator",
    native_resolution: "Originalauflösung (schont Leistung)",
    download_cover: "Spielcover herunterladen",
    builtin_converter: "Integrierter Konverter",
    external_converter: "Externer Konverter",
    other_exe: "Andere .exe verwenden",
    use_builtin: "Zurück zum integrierten",
    program_filter: "Programm",
    convert: "Konvertieren",
    cancel: "Abbrechen",
    step: "Schritt {n} von {total}",
    preparing: "Emulator wird vorbereitet",
    reading: "Disc wird gelesen",
    building: "Paket wird erstellt",
    validating: "Wird geprüft",
    ready: "Paket fertig",
    done: "Konvertierung abgeschlossen und geprüft.",
    show_in_folder: "Im Ordner anzeigen",
    failed: "Das hat nicht geklappt",
    cancelled: "Konvertierung abgebrochen. Es blieben keine Dateien zurück.",
    details: "Details",
    format: "Format wird nicht unterstützt.",
    game_missing: "Die Spieldatei wurde nicht gefunden.",
    no_output: "Zielordner auswählen.",
    title_too_long: "Der Spielname ist länger als 127 Zeichen.",
    converter_missing: "Der gewählte Konverter wurde nicht gefunden.",
    no_serial: "Kein Spielcode gefunden (z. B. SLUS_209.32). Ist es eine PS2-Disc?",
    no_iso: "Im Archiv ist keine ISO-Datei.",
    no_package: "Der Konverter hat kein Paket erstellt.",
    bad_image: "Dieses Bild konnte nicht gelesen werden.",
    old_converter: "Dieser Konverter unterstützt keinen Ladebildschirm.",
    stopped: "Die Konvertierung wurde unerwartet beendet.",
    converter_failed: "Der Konverter wurde mit einem Fehler beendet.",
    input_path: "Ungültiger Spielpfad.",
    output_path: "Ungültiger Zielordner.",
    create_output: "Der Zielordner konnte nicht erstellt werden.",
    temp_dir: "Der temporäre Ordner konnte nicht erstellt werden.",
    output_access: "Keine Schreibrechte im Zielordner.",
    extract: "Der Konverter konnte nicht entpackt werden.",
    start: "Der Konverter konnte nicht gestartet werden (eventuell vom Virenschutz blockiert).",
    wait: "Der Konverter reagiert nicht mehr.",
    read_result: "Das Ergebnis konnte nicht gelesen werden.",
    move_package: "Das Paket konnte nicht in den Zielordner verschoben werden.",
    prepare_images: "Die Bilder konnten nicht vorbereitet werden.",
};

const TR: Texts = Texts {
    app_title: "PS2'den fPKG'ye",
    language: "Dil",
    light_theme: "Açık temayı kullan",
    dark_theme: "Koyu temayı kullan",
    game: "Oyun",
    drop_hint: "Bir dosyayı pencereye sürükleyin veya aşağıdan seçin.",
    choose_game: "Oyun seç",
    game_filter: "PS2 oyunu",
    images: "Görseller (isteğe bağlı)",
    images_hint: "Her boyut olur: görseller konsola göre ayarlanır.",
    icon: "Kare simge",
    background: "Arka plan",
    loading: "Yükleme ekranı",
    choose_image: "Seç",
    remove: "Kaldır",
    automatic: "Otomatik",
    image_filter: "Görsel",
    save_to: "Kayıt yeri",
    save_default: "Varsayılan olarak oyunla aynı klasör.",
    change_folder: "Klasörü değiştir",
    advanced: "Gelişmiş seçenekler",
    console_name: "Konsoldaki ad (boş = otomatik)",
    emulator: "Emülatör",
    native_resolution: "Orijinal çözünürlük (daha hafif)",
    download_cover: "Oyun kapağını indir",
    builtin_converter: "Yerleşik dönüştürücü",
    external_converter: "Harici dönüştürücü",
    other_exe: "Başka bir .exe kullan",
    use_builtin: "Yerleşiğe dön",
    program_filter: "Program",
    convert: "Dönüştür",
    cancel: "İptal",
    step: "Adım {n} / {total}",
    preparing: "Emülatör hazırlanıyor",
    reading: "Disk okunuyor",
    building: "Paket oluşturuluyor",
    validating: "Doğrulanıyor",
    ready: "Paket hazır",
    done: "Dönüştürme tamamlandı ve doğrulandı.",
    show_in_folder: "Klasörde göster",
    failed: "Olmadı",
    cancelled: "Dönüştürme iptal edildi. Geride dosya kalmadı.",
    details: "Ayrıntılar",
    format: "Desteklenmeyen biçim.",
    game_missing: "Oyun dosyası bulunamadı.",
    no_output: "Hedef klasörü seçin.",
    title_too_long: "Oyun adı 127 karakterden uzun.",
    converter_missing: "Seçilen dönüştürücü bulunamadı.",
    no_serial: "Oyun kodu bulunamadı (örn. SLUS_209.32). Bunun bir PS2 diski olduğundan emin olun.",
    no_iso: "Arşivin içinde ISO dosyası yok.",
    no_package: "Dönüştürücü paket oluşturmadı.",
    bad_image: "Bu görsel okunamadı.",
    old_converter: "Bu dönüştürücü yükleme ekranı görselini desteklemiyor.",
    stopped: "Dönüştürme beklenmedik şekilde durdu.",
    converter_failed: "Dönüştürücü hata ile sonlandı.",
    input_path: "Geçersiz oyun yolu.",
    output_path: "Geçersiz hedef klasör.",
    create_output: "Hedef klasör oluşturulamadı.",
    temp_dir: "Geçici klasör oluşturulamadı.",
    output_access: "Hedef klasöre yazma izni yok.",
    extract: "Dönüştürücü çıkarılamadı.",
    start: "Dönüştürücü başlatılamadı (antivirüs engellemiş olabilir).",
    wait: "Dönüştürücü yanıt vermiyor.",
    read_result: "Sonuç okunamadı.",
    move_package: "Paket hedefe taşınamadı.",
    prepare_images: "Görseller hazırlanamadı.",
};

const RU: Texts = Texts {
    app_title: "PS2 в fPKG",
    language: "Язык",
    light_theme: "Светлая тема",
    dark_theme: "Тёмная тема",
    game: "Игра",
    drop_hint: "Перетащите файл в окно или выберите его ниже.",
    choose_game: "Выбрать игру",
    game_filter: "Игра PS2",
    images: "Изображения (необязательно)",
    images_hint: "Любой размер: изображения подгоняются под консоль.",
    icon: "Квадратный значок",
    background: "Фон",
    loading: "Экран загрузки",
    choose_image: "Выбрать",
    remove: "Убрать",
    automatic: "Автоматически",
    image_filter: "Изображение",
    save_to: "Сохранить в",
    save_default: "По умолчанию в папку с игрой.",
    change_folder: "Изменить папку",
    advanced: "Дополнительные параметры",
    console_name: "Название на консоли (пусто = автоматически)",
    emulator: "Эмулятор",
    native_resolution: "Исходное разрешение (меньше нагрузка)",
    download_cover: "Скачать обложку игры",
    builtin_converter: "Встроенный конвертер",
    external_converter: "Внешний конвертер",
    other_exe: "Использовать другой .exe",
    use_builtin: "Вернуть встроенный",
    program_filter: "Программа",
    convert: "Конвертировать",
    cancel: "Отмена",
    step: "Шаг {n} из {total}",
    preparing: "Подготовка эмулятора",
    reading: "Чтение диска",
    building: "Сборка пакета",
    validating: "Проверка",
    ready: "Пакет готов",
    done: "Конвертация завершена и проверена.",
    show_in_folder: "Показать в папке",
    failed: "Не получилось",
    cancelled: "Конвертация отменена. Лишних файлов не осталось.",
    details: "Подробности",
    format: "Формат не поддерживается.",
    game_missing: "Файл игры не найден.",
    no_output: "Выберите папку назначения.",
    title_too_long: "Название игры длиннее 127 символов.",
    converter_missing: "Выбранный конвертер не найден.",
    no_serial: "Код игры не найден (например, SLUS_209.32). Проверьте, что это диск PS2.",
    no_iso: "В архиве нет файла ISO.",
    no_package: "Конвертер не создал пакет.",
    bad_image: "Не удалось прочитать это изображение.",
    old_converter: "Этот конвертер не поддерживает экран загрузки.",
    stopped: "Конвертация неожиданно остановилась.",
    converter_failed: "Конвертер завершился с ошибкой.",
    input_path: "Неверный путь к игре.",
    output_path: "Неверная папка назначения.",
    create_output: "Не удалось создать папку назначения.",
    temp_dir: "Не удалось создать временную папку.",
    output_access: "Нет прав на запись в папку назначения.",
    extract: "Не удалось распаковать конвертер.",
    start: "Не удалось запустить конвертер (возможно, его заблокировал антивирус).",
    wait: "Конвертер перестал отвечать.",
    read_result: "Не удалось прочитать результат.",
    move_package: "Не удалось переместить пакет в папку назначения.",
    prepare_images: "Не удалось подготовить изображения.",
};

const ZH: Texts = Texts {
    app_title: "PS2 转 fPKG",
    language: "语言",
    light_theme: "使用浅色主题",
    dark_theme: "使用深色主题",
    game: "游戏",
    drop_hint: "将文件拖到窗口中，或在下方选择。",
    choose_game: "选择游戏",
    game_filter: "PS2 游戏",
    images: "图片（可选）",
    images_hint: "任意尺寸均可：图片会自动调整为主机所需大小。",
    icon: "方形图标",
    background: "背景图",
    loading: "加载画面",
    choose_image: "选择",
    remove: "移除",
    automatic: "自动",
    image_filter: "图片",
    save_to: "保存到",
    save_default: "默认保存到游戏所在文件夹。",
    change_folder: "更改文件夹",
    advanced: "高级选项",
    console_name: "主机上显示的名称（留空则自动）",
    emulator: "模拟器",
    native_resolution: "原始分辨率（负载更低）",
    download_cover: "下载游戏封面",
    builtin_converter: "内置转换器",
    external_converter: "外部转换器",
    other_exe: "使用其他 .exe",
    use_builtin: "恢复内置转换器",
    program_filter: "程序",
    convert: "转换",
    cancel: "取消",
    step: "第 {n} 步，共 {total} 步",
    preparing: "正在准备模拟器",
    reading: "正在读取光盘",
    building: "正在生成安装包",
    validating: "正在校验",
    ready: "安装包已生成",
    done: "转换完成并已通过校验。",
    show_in_folder: "在文件夹中显示",
    failed: "转换失败",
    cancelled: "已取消转换，未留下任何文件。",
    details: "详细信息",
    format: "不支持该格式。",
    game_missing: "找不到游戏文件。",
    no_output: "请选择目标文件夹。",
    title_too_long: "游戏名称超过 127 个字符。",
    converter_missing: "找不到所选的转换器。",
    no_serial: "未找到游戏编号（例如 SLUS_209.32）。请确认这是 PS2 光盘。",
    no_iso: "压缩包内没有 ISO 文件。",
    no_package: "转换器未生成安装包。",
    bad_image: "无法读取该图片。",
    old_converter: "该转换器不支持加载画面。",
    stopped: "转换意外中止。",
    converter_failed: "转换器出错退出。",
    input_path: "游戏路径无效。",
    output_path: "目标文件夹无效。",
    create_output: "无法创建目标文件夹。",
    temp_dir: "无法创建临时文件夹。",
    output_access: "没有写入目标文件夹的权限。",
    extract: "无法释放转换器。",
    start: "无法启动转换器（可能被杀毒软件拦截）。",
    wait: "转换器停止响应。",
    read_result: "无法读取结果。",
    move_package: "无法将安装包移到目标文件夹。",
    prepare_images: "无法处理图片。",
};

// Every Arabic text starts with an Arabic letter, so it is shaped right to left.
const AR: Texts = Texts {
    app_title: "محوّل PS2 إلى fPKG",
    language: "اللغة",
    light_theme: "استخدام المظهر الفاتح",
    dark_theme: "استخدام المظهر الداكن",
    game: "اللعبة",
    drop_hint: "اسحب الملف إلى النافذة أو اختره من الأسفل",
    choose_game: "اختيار لعبة",
    game_filter: "لعبة PS2",
    images: "الصور (اختياري)",
    images_hint: "أي مقاس مقبول، تُضبط كل صورة لتناسب الجهاز",
    icon: "أيقونة مربعة",
    background: "صورة الخلفية",
    loading: "شاشة التحميل",
    choose_image: "اختيار",
    remove: "إزالة",
    automatic: "تلقائية",
    image_filter: "صورة",
    save_to: "الحفظ في",
    save_default: "افتراضيًا في مجلد اللعبة نفسه",
    change_folder: "تغيير المجلد",
    advanced: "خيارات متقدمة",
    console_name: "الاسم على الجهاز (اتركه فارغًا ليكون تلقائيًا)",
    emulator: "المحاكي",
    native_resolution: "الدقة الأصلية (أخف)",
    download_cover: "تنزيل غلاف اللعبة",
    builtin_converter: "المحوّل المدمج",
    external_converter: "محوّل خارجي",
    other_exe: "استخدام ملف تنفيذي آخر",
    use_builtin: "العودة إلى المدمج",
    program_filter: "برنامج",
    convert: "تحويل",
    cancel: "إلغاء",
    step: "الخطوة {n} من {total}",
    preparing: "جارٍ تجهيز المحاكي",
    reading: "جارٍ قراءة القرص",
    building: "جارٍ إنشاء الحزمة",
    validating: "جارٍ التحقق",
    ready: "الحزمة جاهزة",
    done: "اكتمل التحويل وتم التحقق منه",
    show_in_folder: "عرض في المجلد",
    failed: "تعذّر التحويل",
    cancelled: "أُلغي التحويل ولم تبقَ أي ملفات",
    details: "التفاصيل",
    format: "صيغة غير مدعومة",
    game_missing: "لم يتم العثور على ملف اللعبة",
    no_output: "اختر مجلد الوجهة",
    title_too_long: "اسم اللعبة أطول من 127 حرفًا",
    converter_missing: "لم يتم العثور على المحوّل المختار",
    no_serial: "لم يتم العثور على رمز اللعبة، تأكد من أنه قرص PS2",
    no_iso: "لا يوجد ملف ISO داخل الملف المضغوط",
    no_package: "لم يُنشئ المحوّل أي حزمة",
    bad_image: "تعذّرت قراءة هذه الصورة",
    old_converter: "هذا المحوّل لا يدعم شاشة التحميل",
    stopped: "توقف التحويل بشكل غير متوقع",
    converter_failed: "انتهى المحوّل بخطأ",
    input_path: "مسار اللعبة غير صالح",
    output_path: "مجلد الوجهة غير صالح",
    create_output: "تعذّر إنشاء مجلد الوجهة",
    temp_dir: "تعذّر إنشاء المجلد المؤقت",
    output_access: "لا توجد صلاحية للكتابة في مجلد الوجهة",
    extract: "تعذّر استخراج المحوّل",
    start: "تعذّر تشغيل المحوّل، ربما حظره مضاد الفيروسات",
    wait: "توقف المحوّل عن الاستجابة",
    read_result: "تعذّرت قراءة النتيجة",
    move_package: "تعذّر نقل الحزمة إلى الوجهة",
    prepare_images: "تعذّر تجهيز الصور",
};

fn is_arabic(c: char) -> bool {
    ('\u{0600}'..='\u{06ff}').contains(&c)
}

/// egui shapes right-to-left words but lays runs out left to right. Each token is
/// drawn on its own: an Arabic word, or a stretch of other words kept together.
pub fn tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<(bool, String)> = Vec::new();
    for word in text.split_whitespace() {
        let arabic = word.chars().any(is_arabic);
        match tokens.last_mut() {
            Some((false, last)) if !arabic => {
                last.push(' ');
                last.push_str(word);
            }
            _ => tokens.push((arabic, word.to_string())),
        }
    }
    tokens.into_iter().map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_latin_stretches_together_in_arabic_text() {
        assert_eq!(tokens("محرك Jak v2 هنا"), ["محرك", "Jak v2", "هنا"]);
        assert_eq!(tokens("PS2"), ["PS2"]);
    }

    #[test]
    fn arabic_texts_start_right_to_left() {
        let t = Lang::Ar.texts();
        for text in [t.app_title, t.game_filter, t.step, t.no_iso, t.no_serial] {
            let first = text.chars().find(|c| c.is_alphabetic()).unwrap();
            assert!(is_arabic(first), "{text}");
        }
    }

    #[test]
    fn reads_the_saved_and_the_system_language() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(Lang::from_langid(0x0416), Lang::PtBr);
        assert_eq!(Lang::from_langid(0x0401), Lang::Ar);
        assert_eq!(Lang::from_langid(0x040c), Lang::En);
    }

    #[test]
    fn every_language_fills_the_step_counter() {
        for lang in Lang::ALL {
            let step = lang.texts().step(2);
            assert!(
                step.contains('2') && step.contains('4') && !step.contains('{'),
                "{step}"
            );
        }
    }
}
