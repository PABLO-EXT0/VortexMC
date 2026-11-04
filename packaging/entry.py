"""PyInstaller entry point (absolute import: the frozen app has no `python -m`)."""
from vortexmc.main import main

if __name__ == "__main__":
    raise SystemExit(main())
