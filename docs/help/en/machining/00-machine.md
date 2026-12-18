# Choosing the machine

The machine comes first: its table stands in the view, the parts are brought in onto it, and every program of the
project is written for it.

## How to choose

![The tool "Choose machine" in hand: the table of the machine in the view with a block on it, the lists of the machines and the controllers on the bar.](img/machining-machine.png)

1. Press **Machining** on the path bar. The first time, **Choose machine** opens by itself; later press it on the bar or
   double-click the row of the machine in the **Work plan**.
2. Choose the **Machine**: a model of a known maker, **Router (any size)**, **Mill (any size)**, or a machine of your
   own. Its table appears at once.
3. Leave the **Controller** it names, or choose another.
4. Press Enter.

The choice is remembered: the next project starts on the same machine with no question. Esc leaves it unchosen, and you
are asked again the next time you enter the Machining.

With **No machine** the programs are written for the controller alone, and nothing is checked against a machine. The
controllers are **GRBL 1.1**, **grblHAL**, **LinuxCNC**, **PathPilot**, **Fanuc 0i**, **Mach3**, **Mach4 Mill**, **Haas
NGC**, **Sinumerik (ISO)**, **Sinumerik** and your own files.

## The table

The table is drawn at the size its maker gives. When the maker does not give it, the table is as large as the axes
travel; when the travels are not known either, it is drawn around the parts. The tool says which of them you see.

## Changing the machine

A machine belongs to the whole project. Choose another, and every setup is written for it, the feeds and the speeds
offered are worked out again, and those you typed stay. It is one step: **Undo** takes it back.

In a project of an older version each setup may have its own machine; it opens as it was. Choose a machine, and it
becomes that of every setup.

The project keeps a copy of the machine and of its controller: the programs are written the same on another computer or
when your files are gone. To take your changed file into the project, open **Choose machine** and press Enter.

## What is checked

Before a program is written, it is held against the machine as far as its file says: the path along each axis against
how far the axis travels, the speed of the spindle, the feeds, the tool number against the pockets of the changer.

## When it did not work

- **"The machine chosen is neither built in nor among your machine files".** Put the machine file back in the folder of
  the machines, or choose another machine.
- **"The controller the machine names is neither built in nor among your controller files".** Put its controller file
  back in the folder of the controllers, or correct the machine file.
- **"The copy of the machine kept with the project cannot be read".** Choose the machine again.
- **Your own machine is not in the list.** Its file was not read, or its id is not made of small Latin letters, digits
  and dashes: open it in **Open libraries** and see what is said of it.
