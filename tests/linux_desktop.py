"""Exercise the Linux WebKit UI, GTK file picker and native log engine under Xvfb."""

import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from native_cases import dialogs, display, key, tap, x
from native_network import Atspi, click, elements, find
from native_smoke import wait_for


def open_file(path):
    window, _ = wait_for(lambda: next(iter(dialogs(titles=("open file",))), None))
    x.XRaiseWindow(display, window)
    x.XSetInputFocus(display, window, 1, 0)
    x.XFlush(display)
    time.sleep(0.5)
    key("Control_L", True)
    tap("l")
    key("Control_L", False)

    def location_entry():
        return next((element for element in elements(Atspi.get_desktop(0))
                     if element.get_role_name() == "text"
                     and element.get_state_set().contains(Atspi.StateType.FOCUSED)), None)

    entry = wait_for(location_entry)
    assert Atspi.EditableText.set_text_contents(entry, str(path))
    wait_for(lambda: Atspi.Text.get_text(entry, 0, -1) == str(path))
    time.sleep(0.5)

    def confirm_file():
        if not dialogs(titles=("open file",)):
            return True
        button = find("Open", "push button")
        if button:
            button.do_action(0)
        return False

    wait_for(confirm_file)


def main():
    binary = pathlib.Path(sys.argv[1]).resolve(strict=True)
    fixture = pathlib.Path(__file__).resolve().parent / "fixtures" / "apache-mixed.log"
    with tempfile.TemporaryDirectory(prefix="dfir-linux-desktop-") as temporary:
        directory = pathlib.Path(temporary)
        source = directory / fixture.name
        shutil.copyfile(fixture, source)
        environment = dict(os.environ, NO_AT_BRIDGE="0", LANG="C.UTF-8", LC_ALL="C.UTF-8")
        for variable in ("XDG_CACHE_HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"):
            environment[variable] = str(directory / variable.lower())
        app = subprocess.Popen([binary], env=environment)
        try:
            click("Import log file")
            open_file(source)
            wait_for(lambda: find("All sources (1)"))
            wait_for(lambda: any(
                element.get_text_iface()
                and Atspi.Text.get_text(element, 0, -1).startswith("Imported 13 events from 13 lines.")
                for element in elements(Atspi.get_desktop(0))
            ))
            print("Linux desktop passed: GTK file selection and native source publication.")
        except Exception:
            print("Open dialog visible:", bool(dialogs(titles=("open file",))))
            print("Import error visible:", bool(find("Dismiss error")))
            raise
        finally:
            app.terminate()
            app.wait(timeout=10)


if __name__ == "__main__":
    main()
