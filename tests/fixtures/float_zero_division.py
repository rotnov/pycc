# #1303: ZeroDivisionError messages for true division (int/int and
# float/float) and float `//` / `%` by zero must match CPython 3.14.7
# ("division by zero" for all four).
def main() -> None:
    a: int = 1
    b: int = 0
    try:
        f: float = a / b
        print(f)
    except ZeroDivisionError as e:
        print(e)
    x: float = 1.0
    y: float = 0.0
    try:
        z: float = x / y
        print(z)
    except ZeroDivisionError as e:
        print(e)
    try:
        w: float = x // y
        print(w)
    except ZeroDivisionError as e:
        print(e)
    try:
        v: float = x % y
        print(v)
    except ZeroDivisionError as e:
        print(e)


main()
