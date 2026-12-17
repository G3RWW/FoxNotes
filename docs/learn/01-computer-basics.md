# 1. Computer basics

**What you'll learn:** what files, folders and paths are, what the terminal is and how to run a command in it, and the difference between source code and an app.

## Files and folders

A **file** holds information: a photo, a document, a note. It has a name and usually an **extension**, the letters after the last dot. `Shopping.md` has the extension `md`. The extension tells programs what kind of file it is.

A **folder** (also called a **directory**) holds files and other folders. Think of a filing cabinet: drawers (folders) hold folders, and folders hold sheets of paper (files).

FoxNotes notes are plain files ending in `.md`. A folder full of notes is called a **vault**. Obsidian uses the same idea.

## Paths

A **path** is the address of a file or folder. It lists the folders you walk through to reach it.

```
C:\Users\you\Documents\MyVault\Ideas\Fox.md
```

- `C:` is the drive.
- Each `\` goes one folder deeper.
- `Fox.md` is the file at the end.

Windows writes paths with a backslash `\`. Many programming tools, including this project, often use a forward slash `/` instead. Both mean "go one folder deeper".

Two kinds of path:

- **Absolute path:** starts from the drive, like the one above. It works from anywhere.
- **Relative path:** starts from where you are now, like `Ideas/Fox.md`. FoxNotes stores note paths this way, relative to the vault folder.

Two special names: `.` means "this folder", `..` means "the folder above". `..` matters later: [chapter 6](06-the-backend-rust-and-the-vault.md) shows why the app refuses paths that contain it.

A name that starts with a dot, like `.obsidian`, is **hidden** by convention. Obsidian keeps its settings there. FoxNotes never touches it.

## The terminal

A **terminal** is a window where you control the computer by typing instead of clicking. You type a line of text, press Enter, and the computer does what it says and prints an answer.

Why bother? Developer tools are built for it. It is also precise: a typed command does exactly the same thing every time, and you can copy it to someone else.

On Windows 11 you will use **PowerShell**, a program that runs inside the terminal and understands commands. To open it: press the Windows key, type `PowerShell`, press Enter. (Windows Terminal, which is pre-installed on Windows 11, also works and opens PowerShell by default.)

You will see a line ending in `>`, like:

```
PS C:\Users\you>
```

This is the **prompt**. It means "ready for a command", and it shows the **current folder** (where you are now).

## Running a command

A **command** is a line of text telling the computer to do one thing. Most look like this:

```
name  argument  --option
```

- The **name** is the program or command.
- An **argument** is what to act on.
- An **option** (or **flag**) changes how it behaves. Options usually start with `-` or `--`.

### Try it: look around

These commands only look. They change nothing.

```powershell
pwd
```

`pwd` means "print working directory": it shows the current folder.

```powershell
ls
```

`ls` lists the files and folders in the current folder.

```powershell
cd Documents
pwd
cd ..
pwd
```

`cd` means "change directory". `cd Documents` walks into `Documents`. `cd ..` walks back up one folder. Run `pwd` after each to see where you are.

Tips:
- Press **Tab** after typing the first letters of a name and PowerShell completes it.
- Press the **Up arrow** to bring back the previous command.
- Press **Ctrl+C** to stop a command that is running.
- If a path has spaces, put it in quotes: `cd "My Documents"`.

### Try it: make a throwaway folder

```powershell
mkdir fox-practice
cd fox-practice
echo "Hello fox" > hello.md
ls
cat hello.md
```

Line by line:

1. `mkdir fox-practice` makes a new folder.
2. `cd fox-practice` goes into it.
3. `echo "Hello fox" > hello.md` writes the text into a new file. The `>` means "send the output into this file instead of the screen".
4. `ls` shows the file is there.
5. `cat hello.md` prints what is inside it.

When you are done, delete it:

```powershell
cd ..
Remove-Item fox-practice -Recurse
```

`-Recurse` means "and everything inside". Be careful with this one: there is no recycle bin. It is safe here because the folder is your own throwaway.

## What is a program?

A **program** is a file containing instructions the computer can run. When you double-click an `.exe` file, Windows runs the program inside it. PowerShell, your browser and Obsidian are programs.

A command like `git` or `node` is just the name of a program. When you type it, PowerShell finds the program and runs it. Windows knows where to look because of a list of folders called **PATH** (the environment variable, not to be confused with a file path). Installing a developer tool usually adds its folder to this list.

To check a program is installed, ask it for its version:

```powershell
git --version
```

If it prints a version, it works. If PowerShell says "not recognized", it is not installed or the terminal needs to be closed and reopened.

## Source code vs an app

**Source code** is text that humans write and read. It is made of files like `main.rs` or `App.tsx`. You can open them in any text editor.

An **app** is what the computer runs: the `.exe` you double-click. The computer cannot run source code directly. A tool turns source code into an app. That step is called **building** (or **compiling**). Chapter 3 explains it.

An analogy: source code is a recipe, the app is the cooked meal. Reading the recipe tells you what the meal will be. Changing the recipe changes the next meal, not the one on your plate.

This matters for FoxNotes: when you or Claude change a file, nothing changes in an already-built app until it is built again.

## Text editors

You edit source code in a **code editor**, which is a text editor with helpers such as colour for different parts of the code. Visual Studio Code (VS Code) is the common free one. You can also ask Claude to make edits. Do not use Word: it adds hidden formatting that breaks code.

## Next

Next: [02 Git and GitHub](02-git-and-github.md)
