//! The most used commands of each command line, shown on the "Useful commands" page.
//! The descriptions are English keys, translated by `i18n::t` when shown.

use crate::term::Shell;

pub struct Group {
    pub title: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

const CMD: &[Group] = &[
    Group {
        title: "Folders and files",
        items: &[
            ("dir", "Lists the files and folders of the current place"),
            ("cd name", "Goes into a folder"),
            ("cd ..", "Goes up one folder"),
            ("cd /d D:\\", "Switches to another drive"),
            ("mkdir name", "Creates a folder"),
            ("rmdir /s name", "Deletes a folder and everything in it"),
            ("copy a.txt b.txt", "Copies a file"),
            ("xcopy source destination /e", "Copies a whole folder"),
            ("move a.txt folder\\", "Moves a file"),
            ("ren old new", "Renames a file"),
            ("del file.txt", "Deletes a file"),
            ("type file.txt", "Shows the text of a file"),
            ("tree", "Shows the folders as a tree"),
            ("cls", "Clears the screen"),
        ],
    },
    Group {
        title: "Search",
        items: &[
            ("findstr \"text\" *.txt", "Searches for text inside files"),
            ("dir /s *.pdf", "Searches for files by name, in every folder"),
            ("where program", "Tells where a program is"),
        ],
    },
    Group {
        title: "System",
        items: &[
            ("ver", "Shows the Windows version"),
            ("systeminfo", "Information about the computer"),
            ("tasklist", "Lists the running programs"),
            ("taskkill /im name.exe /f", "Force-closes a program"),
            ("echo %PATH%", "Shows the paths where Windows looks for programs"),
            ("set", "Shows the system variables"),
            ("hostname", "Name of the computer"),
            ("shutdown /r /t 0", "Restarts the computer now"),
        ],
    },
    Group {
        title: "Network",
        items: &[
            ("ipconfig", "Shows the network address (IP)"),
            ("ipconfig /all", "Shows every network detail"),
            ("ping google.com", "Tests whether there is an internet connection"),
            ("tracert google.com", "Shows the path to a website"),
            ("netstat -ano", "Shows the open connections"),
            ("nslookup google.com", "Looks up the address of a website"),
        ],
    },
    Group {
        title: "Help",
        items: &[
            ("help", "List of the cmd commands"),
            ("dir /?", "Help for a command (swap 'dir' for any other)"),
            ("doskey /history", "Shows the commands already used"),
        ],
    },
];

const POWERSHELL: &[Group] = &[
    Group {
        title: "Folders and files",
        items: &[
            ("Get-ChildItem", "Lists files and folders (also: ls, dir)"),
            ("Set-Location name", "Goes into a folder (also: cd)"),
            ("Set-Location ..", "Goes up one folder"),
            ("New-Item -ItemType Directory name", "Creates a folder"),
            ("New-Item file.txt", "Creates an empty file"),
            ("Copy-Item a.txt b.txt", "Copies a file"),
            ("Move-Item a.txt folder\\", "Moves a file"),
            ("Rename-Item old new", "Renames something"),
            ("Remove-Item name -Recurse", "Deletes a file or folder"),
            ("Get-Content file.txt", "Shows the text of a file"),
            ("Clear-Host", "Clears the screen"),
        ],
    },
    Group {
        title: "Search",
        items: &[
            ("Select-String \"text\" *.txt", "Searches for text inside files"),
            ("Get-ChildItem -Recurse -Filter *.pdf", "Searches for files in every folder"),
            ("Get-Command name", "Tells where a command or program is"),
        ],
    },
    Group {
        title: "System",
        items: &[
            ("Get-Process", "Lists the running programs"),
            ("Stop-Process -Name name -Force", "Force-closes a program"),
            ("Get-Service", "Lists the Windows services"),
            ("Get-ComputerInfo", "Information about the computer"),
            ("Get-Date", "Shows the date and time"),
            ("$env:PATH", "Shows the paths where Windows looks for programs"),
            ("Restart-Computer", "Restarts the computer"),
        ],
    },
    Group {
        title: "Network",
        items: &[
            ("Get-NetIPAddress", "Shows the network addresses (IP)"),
            ("Test-Connection google.com", "Tests whether there is an internet connection"),
            ("Invoke-WebRequest https://example.com", "Downloads a page"),
            ("Get-NetTCPConnection", "Shows the open connections"),
        ],
    },
    Group {
        title: "Combine commands",
        items: &[
            ("Get-Process | Sort-Object CPU -Descending | Select-Object -First 5", "The 5 programs that use the processor most"),
            ("Get-ChildItem | Where-Object Length -gt 1MB", "Files larger than 1 MB"),
        ],
    },
    Group {
        title: "Help",
        items: &[
            ("Get-Help Get-Process", "Help for a command (swap it for any other)"),
            ("Get-Command", "List of every command"),
            ("Get-History", "Shows the commands already used"),
            ("Get-Alias", "Shows the shortcuts (ls, cd, cat…)"),
        ],
    },
];

pub fn groups(shell: Shell) -> &'static [Group] {
    match shell {
        Shell::Cmd => CMD,
        Shell::PowerShell => POWERSHELL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_lists_are_filled() {
        for s in [Shell::Cmd, Shell::PowerShell] {
            let g = groups(s);
            assert!(g.len() >= 4);
            for grp in g {
                assert!(!grp.items.is_empty());
                for (c, d) in grp.items {
                    assert!(!c.is_empty() && !d.is_empty());
                }
            }
        }
    }
}
