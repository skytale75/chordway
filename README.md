Inspired by Rofi, and neovim "which key" I want a wayland program that is specifically built to organize binds.

The idea is to have a template that allows you to add keybinds to it, that you can use over and over again for specific purposes.

So, here is a description, in theory of how it would work.

I press "super + w" to open up a workspaces window. A gui window pops up, something native to wayland would  be good, something that will work in hyprland first, but maybe niri and mangowm too.

Anyways, a list of all numbered and numbered workspaces pops up, and all active special workspaces on hyprland.

If i press 1 i will be taken to the first workspace, if i press alt + 1 it will move the active window (not this one) to the first workspace.

The images ./1x/normal.png and ./1x/alt.png should represent what happens. When the keybind is pressed it will open up with the default background color, and when alt is pressed the  background ccolors will change. I would like those colors to be customizable. I would also like it to change to a different color if shift is changed.

When not dealing with workspaces, when building a different instance say for screenshots and ocr's instead, or anything else i would like the title of the bind to show up after an assigned number.

There should be a bind generator window for users to easily add their own keybinds. It should include a way to add the binds themselves, a title to the window, a description of the binds window, an alternative description to acompany binds that include shift or alt, the ability to customize the colors of the text the buttons, the backgrounds, maybe the buttons border width and wether or not it they have borders, or are rounded. It should also make the configs executible by default and have a text field giving the appropriate command to plug into their window managers keybind configuration.
