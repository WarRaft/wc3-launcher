//! The interface's words in the system's language: Russian (also for
//! Ukrainian and Belarusian), else English.

use std::sync::OnceLock;

// Some are Windows' and Linux's windows' only, some macOS's.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Key {
    Title,
    Folder,
    Choose,
    Play,
    ChooseFolder,
    NotTheGame,
    /// `{v}`: the version.
    OtherVersion,
    /// `{v}`: the version.
    Ready,
    NoWc3Run,
    Started,
    Games,
    Join,
    Leave,
    Host,
    Start,
    SignIn,
    SigningIn,
    SignedIn,
    SignInFailed,
    SignInFirst,
    SignedInPage,
    SignInFailedPage,
    Joined,
    Say,
    /// `{n}`: seconds.
    StartsIn,
    GameStarting,
    MapDownloading,
    /// The list's state words.
    Lobby,
    Playing,
    Maps,
    /// A free slot taken.
    Take,
    Open,
    Closed,
    /// The tables' columns.
    ColGame,
    ColMap,
    ColHost,
    ColPlayers,
    ColState,
    ColType,
    ColAuthor,
    /// The map types.
    Melee,
    Forces,
    Fixed,
    NoMaps,
    NoMapsFound,
    /// `{n}`: a team's number.
    Team,
    SignInToChat,
    /// The side's menu.
    MenuGames,
    MenuMaps,
    /// The Games page's search, filters, switch.
    SearchMaps,
    Filters,
    HostedOnly,
    /// Sets of tags hidden from the maps: the pull-down, its items, the
    /// line saying them, the dialog.
    HideTags,
    NewSet,
    /// `{set}`.
    ShowAgain,
    /// `{sets}`.
    NotShown,
    HideTagsAbout,
    /// `{tag}`.
    NoSuchTag,
    Ok,
    Cancel,
    Any,
    NothingHosted,
    MenuLobby,
    MenuGame,
    MenuReports,
    MenuSettings,
    /// The Settings page's line under its title.
    SettingsNote,
    /// `{why}`, `{path}`.
    GameStopped,
    ReportEnded,
    /// `{why}`.
    ReportStopped,
    ReportRunning,
    NoReports,
    OpenFolder,
    Copy,
    Copied,
    /// The chat rooms: the site's; `{name}`: a map's, a game's.
    ChatGlobal,
    ChatMap,
    ChatGame,
    NotInGame,
    SignOut,
    NotSignedIn,
    /// Updates: `{m}` this version, `{v}` the new one, `{p}` percents.
    UpdateIdle,
    UpdateAsking,
    UpdateLatest,
    UpdateLoading,
    UpdateReady,
    UpdateOut,
    UpdateFailed,
    UpdateNotTaken,
    UpdateCheck,
    UpdateRestart,
    UpdateGet,
}

/// The system's language (its first preferred), lowercase: `ru`, `en-us` ...
fn system_language() -> String {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::NSLocale;
        if let Some(l) = NSLocale::preferredLanguages().firstObject() {
            return l.to_string().to_lowercase();
        }
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(&mut b) };
        if n > 1 {
            return String::from_utf16_lossy(&b[..n as usize - 1]).to_lowercase();
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_lowercase()
}

pub fn russian() -> bool {
    static R: OnceLock<bool> = OnceLock::new();
    *R.get_or_init(|| ["ru", "uk", "be"].iter().any(|l| system_language().starts_with(l)))
}

pub fn t(k: Key) -> &'static str {
    let (en, ru) = match k {
        Key::Title => ("Warcraft III", "Warcraft III"),
        Key::Folder => ("Game folder:", "Папка игры:"),
        Key::Choose => ("Choose…", "Выбрать…"),
        Key::Play => ("Play", "Играть"),
        Key::ChooseFolder => ("Choose the folder of Warcraft III 1.26a.", "Выберите папку Warcraft III 1.26a."),
        Key::NotTheGame => ("No Warcraft III here: no Game.dll.", "Здесь нет Warcraft III: нет Game.dll."),
        Key::OtherVersion => ("Warcraft III {v}: only 1.26a runs.", "Warcraft III {v}: запускается только 1.26a."),
        Key::Ready => ("Warcraft III {v}.", "Warcraft III {v}."),
        Key::NoWc3Run => ("wc3-run isn't found.", "wc3-run не найден."),
        Key::Started => ("The game is started.", "Игра запущена."),
        Key::Games => ("Games on WarRaft:", "Игры на WarRaft:"),
        Key::Join => ("Join", "Войти"),
        Key::Leave => ("Leave", "Выйти"),
        Key::Host => ("Host", "Создать"),
        Key::Start => ("Start", "Начать"),
        Key::SignIn => ("Sign in…", "Войти на сайт…"),
        Key::SigningIn => ("Allow the launcher in the browser.", "Разрешите лаунчер в браузере."),
        Key::SignedIn => ("Signed in.", "Вход выполнен."),
        Key::SignInFailed => ("Not signed in:", "Вход не удался:"),
        Key::SignInFirst => ("Sign in to host a game.", "Чтобы создать игру, войдите на сайт."),
        Key::SignedInPage => ("Signed in: back to the launcher.", "Вход выполнен: вернитесь в лаунчер."),
        Key::SignInFailedPage => ("Not signed in. Try again from the launcher.", "Вход не удался. Попробуйте ещё раз из лаунчера."),
        Key::Joined => ("In the lobby: the game starts when its host starts it.", "Вы в лобби: игра запустится, когда хозяин нажмёт «Начать»."),
        Key::Say => ("Say", "Сказать"),
        Key::StartsIn => ("Starts in {n}…", "Начало через {n}…"),
        Key::GameStarting => ("The game is starting.", "Игра запускается."),
        Key::MapDownloading => ("Downloading the map…", "Скачивается карта…"),
        Key::Lobby => ("lobby", "лобби"),
        Key::Playing => ("playing", "идёт"),
        Key::Maps => ("Maps to host:", "Карты для игры:"),
        Key::Take => ("Take", "Занять"),
        Key::Open => ("Open", "Открыт"),
        Key::Closed => ("Closed", "Закрыт"),
        Key::ColGame => ("Game", "Игра"),
        Key::ColMap => ("Map", "Карта"),
        Key::ColHost => ("Host", "Хозяин"),
        Key::ColPlayers => ("Players", "Игроки"),
        Key::ColState => ("State", "Состояние"),
        Key::ColType => ("Type", "Тип"),
        Key::ColAuthor => ("Author", "Автор"),
        Key::Melee => ("Melee", "Мили"),
        Key::Forces => ("Custom forces", "Свои команды"),
        Key::Fixed => ("Fixed settings", "Без выбора"),
        Key::NoMaps => ("No maps on the site.", "На сайте нет карт."),
        Key::NoMapsFound => ("No maps found: change the search or the filters (hidden tags too).", "Карт не найдено: измените поиск или фильтры (и скрытые теги)."),
        Key::Team => ("Team {n}", "Команда {n}"),
        Key::SignInToChat => ("Sign in to chat.", "Чтобы писать в чат, войдите на сайт."),
        Key::MenuGames => ("Games", "Игры"),
        Key::MenuMaps => ("Maps", "Карты"),
        Key::SearchMaps => ("Search maps", "Поиск карт"),
        Key::Filters => ("Filters", "Фильтры"),
        Key::HostedOnly => ("Hosted only", "Только хостящиеся"),
        Key::HideTags => ("Hide tags", "Скрыть теги"),
        Key::NewSet => ("New set…", "Новый набор…"),
        Key::ShowAgain => ("Show again: {set}", "Показывать снова: {set}"),
        Key::NotShown => ("Not shown: {sets}", "Не показываются: {sets}"),
        Key::HideTagsAbout => ("Maps whose post has all the tags of the set won't be shown. Kept in the launcher.", "Карты, у поста которых есть все теги набора, не будут показываться. Хранится в лаунчере."),
        Key::NoSuchTag => ("#{tag}: no such tag on the site.", "#{tag}: на сайте нет такого тега."),
        Key::Ok => ("OK", "OK"),
        Key::Cancel => ("Cancel", "Отмена"),
        Key::Any => ("Any", "Любой"),
        Key::NothingHosted => ("Nothing is hosted now: choose a map and Host.", "Сейчас ничего не хостится: выберите карту и нажмите «Создать»."),
        Key::MenuLobby => ("Lobby", "Лобби"),
        Key::MenuGame => ("Warcraft III", "Warcraft III"),
        Key::MenuReports => ("Reports", "Отчёты"),
        Key::MenuSettings => ("Settings", "Настройки"),
        Key::SettingsNote => ("The game's graphics: the game takes them when it starts.", "Графика игры: применяется при запуске игры."),
        Key::GameStopped => ("The game stopped ({why}). Its report is in Reports: {path}", "Игра остановилась ({why}). Отчёт в «Отчётах»: {path}"),
        Key::ReportEnded => ("ended", "завершилась"),
        Key::ReportStopped => ("stopped: {why}", "упала: {why}"),
        Key::ReportRunning => ("running, or the launcher stopped", "идёт или лаунчер закрыт"),
        Key::NoReports => ("No reports yet: each game's run writes one.", "Отчётов пока нет: каждый запуск игры пишет свой."),
        Key::OpenFolder => {
            if cfg!(target_os = "macos") {
                ("Show in Finder", "Показать в Finder")
            } else if cfg!(windows) {
                ("Show in Explorer", "Показать в Проводнике")
            } else {
                ("Show in Files", "Показать в файлах")
            }
        }
        Key::Copy => ("Copy", "Копировать"),
        Key::Copied => ("The report is copied.", "Отчёт скопирован."),
        Key::ChatGlobal => ("Everyone", "Общий"),
        Key::ChatMap => ("Map: {name}", "Карта: {name}"),
        Key::ChatGame => ("Game: {name}", "Игра: {name}"),
        Key::NotInGame => ("Not in a game: join one, or host a map.", "Вы не в игре: войдите в игру или создайте свою из карты."),
        Key::SignOut => ("Sign out", "Выйти"),
        Key::NotSignedIn => ("Not signed in", "Вход не выполнен"),
        Key::UpdateIdle => ("Version {m}", "Версия {m}"),
        Key::UpdateAsking => ("Version {m}: checking for updates…", "Версия {m}: проверяем обновления…"),
        Key::UpdateLatest => ("Version {m}: the latest", "Версия {m}: последняя"),
        Key::UpdateLoading => ("Version {m}: downloading {v}, {p}%", "Версия {m}: скачивается {v}, {p}%"),
        Key::UpdateReady => ("Version {m}: {v} is ready, restart to finish", "Версия {m}: {v} готова, осталось перезапустить"),
        Key::UpdateOut => ("Version {m}: {v} is out", "Версия {m}: вышла {v}"),
        Key::UpdateFailed => ("Version {m}: not updated: {why}", "Версия {m}: обновить не вышло: {why}"),
        Key::UpdateNotTaken => ("{v} didn't install last time", "{v} в прошлый раз не установилась"),
        Key::UpdateCheck => ("Check for updates", "Проверить обновления"),
        Key::UpdateRestart => ("Restart", "Перезапустить"),
        Key::UpdateGet => ("Download", "Скачать"),
    };
    if russian() { ru } else { en }
}

/// A player colour's name (0 red .. 11 brown).
pub fn color_name(c: u8) -> &'static str {
    const EN: [&str; 12] = ["Red", "Blue", "Teal", "Purple", "Yellow", "Orange", "Green", "Pink", "Gray", "Light Blue", "Dark Green", "Brown"];
    const RU: [&str; 12] = ["Красный", "Синий", "Бирюзовый", "Фиолетовый", "Жёлтый", "Оранжевый", "Зелёный", "Розовый", "Серый", "Голубой", "Тёмно-зелёный", "Коричневый"];
    let i = (c as usize).min(11);
    if russian() { RU[i] } else { EN[i] }
}

/// The player colours as the game draws them (RGB).
pub const COLORS: [(u8, u8, u8); 12] =
    [(255, 3, 3), (0, 66, 255), (28, 230, 185), (84, 0, 129), (255, 252, 1), (254, 138, 14), (32, 192, 0), (229, 91, 176), (149, 150, 151), (126, 191, 241), (16, 98, 70), (78, 42, 4)];

/// The races a player chooses from (the site's names) and theirs here.
pub const RACES: [&str; 5] = ["human", "orc", "undead", "nightelf", "random"];

pub fn race_name(r: &str) -> &'static str {
    let (en, ru) = match r {
        "human" => ("Human", "Люди"),
        "orc" => ("Orc", "Орда"),
        "undead" => ("Undead", "Нежить"),
        "nightelf" => ("Night Elf", "Ночные эльфы"),
        _ => ("Random", "Случайная"),
    };
    if russian() { ru } else { en }
}

/// A computer of a level (0 easy, 1 normal, 2 insane).
pub fn computer_name(ai: u8) -> &'static str {
    let (en, ru) = match ai {
        0 => ("Computer (Easy)", "Компьютер (лёгкий)"),
        2 => ("Computer (Insane)", "Компьютер (сильный)"),
        _ => ("Computer (Normal)", "Компьютер (обычный)"),
    };
    if russian() { ru } else { en }
}

/// A map's layout (melee, forces, fixed) in words.
pub fn layout_name(l: &str) -> &'static str {
    t(match l {
        "melee" => Key::Melee,
        "fixed" => Key::Fixed,
        _ => Key::Forces,
    })
}
