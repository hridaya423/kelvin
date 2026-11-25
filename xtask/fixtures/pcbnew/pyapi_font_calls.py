FONT_TEXTS = sorted((item for item in board.GetDrawings() if item.GetClass() == "PCB_TEXT" and item.GetFontName()), key=uuid_of)
call("fonttext.count", lambda: len(FONT_TEXTS))
for _text in FONT_TEXTS:
    _identity = uuid_of(_text)
    call(f"fonttext[{_identity}].GetBoundingBox", lambda _text=_text: _text.GetBoundingBox())
    if _text.GetTextAngle().AsDegrees() == 0:
        call(f"fonttext[{_identity}].GetTextBox", lambda _text=_text: _text.GetTextBox(None, -1))
