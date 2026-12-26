//! Phosphor icons compiled into the editor binary.

use gpui_component::Icon;

macro_rules! icon_set {
    ($($name:ident => $file:literal),* $(,)?) => {
        $(
            #[must_use]
            pub fn $name() -> Icon {
                Icon::default().data(include_bytes!(concat!(
                    "../assets/icons/phosphor/regular/",
                    $file,
                    ".svg"
                )))
            }
        )*
    };
}

icon_set!(
    squares_four => "squares-four",
    stack => "stack",
    cube => "cube",
    folder_open => "folder-open",
    desktop => "desktop",
    sun => "sun",
    moon => "moon",
    pencil_simple => "pencil-simple",
    check_circle => "check-circle",
    warning_circle => "warning-circle",
    x_circle => "x-circle",
    floppy_disk => "floppy-disk",
    file_code => "file-code",
    pulse => "pulse",
    eye => "eye",
    file_text => "file-text",
    brackets_curly => "brackets-curly",
    phone => "phone",
    chat_circle => "chat-circle",
    lightning => "lightning",
    house => "house",
    arrow_left => "arrow-left",
    plus => "plus",
    trash => "trash",
    x => "x",
    users_three => "users-three",
    question => "question",
);
