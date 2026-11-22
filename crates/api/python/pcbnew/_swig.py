class SwigPyIterator:
    def __init__(self, iterable=()):
        self._iterator = iter(iterable)

    def __iter__(self):
        return self

    def __next__(self):
        return next(self._iterator)

    def next(self):
        return next(self._iterator)
