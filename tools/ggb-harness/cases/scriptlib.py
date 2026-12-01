"""The steps of the groups that run GGBScript."""


def script(label, event, text):
    return {"action": "set_script", "label": label, "event": event, "text": text}


def click(label):
    return {"action": "click", "label": label}


def drag_end(label):
    """The end of a drag of the object, as its drag-end script sees it."""
    return {"action": "drag_end", "label": label}


def run(line):
    return {"action": "run", "line": line}


def look(label, *fields):
    """The named presentation fields of an object."""
    return {"action": "look", "label": label, "fields": list(fields)}


def look_at_view(*fields):
    """The named fields of the first view."""
    return {"action": "look", "fields": list(fields)}
