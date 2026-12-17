"""Gera app/icone.png (256x256): um razonete "T" branco sobre um quadrado azul de cantos redondos.
Sem dependências (só zlib e struct): rode uma vez e versione o PNG.
    python scripts/icone.py
"""
import struct
import zlib
from pathlib import Path

LADO = 256
RAIO = 48
AZUL = (37, 99, 235, 255)
BRANCO = (255, 255, 255, 255)
VAZIO = (0, 0, 0, 0)


def dentro_do_quadrado(x, y):
    # cantos arredondados: fora do raio de cada canto é transparente
    cx = min(max(x, RAIO), LADO - 1 - RAIO)
    cy = min(max(y, RAIO), LADO - 1 - RAIO)
    return (x - cx) ** 2 + (y - cy) ** 2 <= RAIO**2


def no_razonete(x, y):
    barra = 56 <= x < 200 and 64 <= y < 88  # traço de cima do "T"
    haste = 116 <= x < 140 and 64 <= y < 196  # traço do meio
    return barra or haste


def pixel(x, y):
    if not dentro_do_quadrado(x, y):
        return VAZIO
    return BRANCO if no_razonete(x, y) else AZUL


def bloco(tipo, dados):
    return struct.pack(">I", len(dados)) + tipo + dados + struct.pack(">I", zlib.crc32(tipo + dados))


linhas = b"".join(b"\0" + bytes(c for x in range(LADO) for c in pixel(x, y)) for y in range(LADO))
png = (
    b"\x89PNG\r\n\x1a\n"
    + bloco(b"IHDR", struct.pack(">IIBBBBB", LADO, LADO, 8, 6, 0, 0, 0))
    + bloco(b"IDAT", zlib.compress(linhas, 9))
    + bloco(b"IEND", b"")
)
destino = Path(__file__).resolve().parent.parent / "app" / "icone.png"
destino.write_bytes(png)
assert destino.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
print(f"{destino} ({len(png)} bytes)")
