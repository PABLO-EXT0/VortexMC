"""Scene overrides: what each (layout, page) sets on top of the autofilled placeholders. Plain dicts: {Global: {prop: value}}."""

def scene(layout, page):
    return {"U4": {"route": "home"}}
