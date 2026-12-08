// Port of wxWidgets 3.2.8 src/common/cmdline.cpp (ConvertStringToArgs, wxCMD_LINE_SPLIT_UNIX) and src/unix/utilsunx.cpp (wxExecute of a command string).
// wxWidgets is licensed under the wxWindows Library Licence, Version 3.1.

fn split(command: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut rest = command.chars().peekable();
    loop {
        while rest.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
        if rest.peek().is_none() {
            return arguments;
        }
        let mut argument = String::new();
        let (mut escaped, mut quote) = (false, None);
        for c in rest.by_ref() {
            if escaped {
                escaped = false;
            } else {
                match quote {
                    Some(open) if c == open => {
                        quote = None;
                        continue;
                    }
                    Some(_) => {}
                    None if matches!(c, '\'' | '"') => {
                        quote = Some(c);
                        continue;
                    }
                    None if matches!(c, ' ' | '\t') => break,
                    None => {}
                }
                escaped = c == '\\';
                if escaped {
                    continue;
                }
            }
            argument.push(c);
        }
        arguments.push(argument);
    }
}

#[cfg(not(windows))]
pub fn execute(command: &str) {
    if let Some((program, arguments)) = split(command).split_first() {
        let _ = std::process::Command::new(program).args(arguments).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_split_into_arguments_as_wx_does_it() {
        assert_eq!(split("open  -R \"/a b/$(id)/`x`;y.kicad_sym\""), ["open", "-R", "/a b/$(id)/`x`;y.kicad_sym"]);
        assert_eq!(split("a\\ b 'c d' e\\\\f --x=\"y 'z'\" \"q\\\"r\" \"\""), ["a b", "c d", "e\\f", "--x=y 'z'", "q\"r", ""]);
        assert!(split(" \t ").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_path_with_shell_syntax_reaches_the_program_as_it_is_and_runs_nothing() {
        let folder = std::env::temp_dir().join(format!("kelvin-no-shell-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let literal = folder.join("$(echo ran) `echo ran` $HOME");
        execute(&format!("touch \"{}\"", literal.display()));
        for _ in 0..100 {
            if std::fs::read_dir(&folder).unwrap().next().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let made: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()).collect();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(made, [literal]);
    }
}
