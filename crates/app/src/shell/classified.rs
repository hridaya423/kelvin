#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    Window,
    Carried,
    Handed,
    Tab,
}

macro_rules! classified {
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $( $class:ident $field_vis:vis $field:ident : $ty:ty, )* }) => {
        $(#[$meta])*
        $vis struct $name {
            $( $field_vis $field: $ty, )*
        }

        impl $name {
            pub(crate) fn swap_fields(&mut self, other: &mut Self, classes: &[$crate::shell::classified::Class]) {
                $(
                    if classes.contains(&$crate::shell::classified::Class::$class) {
                        std::mem::swap(&mut self.$field, &mut other.$field);
                    }
                )*
            }

            #[cfg(test)]
            pub(crate) fn field_names(class: $crate::shell::classified::Class) -> Vec<&'static str> {
                let mut names = Vec::new();
                $( if class == $crate::shell::classified::Class::$class { names.push(stringify!($field)); } )*
                names
            }
        }
    };
}

pub(crate) use classified;
