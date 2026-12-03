"""Sample files for the Linux checks in GitHub Actions: a folder of small
PNG pictures and, optionally, a two-page PDF (one portrait, one landscape)."""
import pathlib, struct, sys, zlib

def png(w, h, colour):
    raw = b"".join(b"\0" + bytes(colour) * w for _ in range(h))
    chunk = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")

def pdf():
    pages = [(595, 842, "1 0 0 rg 50 50 200 300 re f"), (842, 595, "0 0 1 rg 100 100 400 200 re f")]
    objects = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [%s] /Count %d >>" % (" ".join(f"{3 + 2 * i} 0 R" for i in range(len(pages))), len(pages))]
    for i, (w, h, draw) in enumerate(pages):
        objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {4 + 2 * i} 0 R >>")
        objects.append(f"<< /Length {len(draw)} >>\nstream\n{draw}\nendstream")
    out, offsets = b"%PDF-1.4\n", []
    for n, body in enumerate(objects, 1):
        offsets.append(len(out)); out += f"{n} 0 obj\n{body}\nendobj\n".encode()
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode() + b"".join(f"{o:010d} 00000 n \n".encode() for o in offsets)
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return out

if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1]); folder.mkdir(parents=True, exist_ok=True)
    for i, (size, colour) in enumerate([((64, 48), (200, 30, 30)), ((48, 64), (30, 160, 30)), ((80, 40), (30, 30, 200)), ((50, 50), (220, 180, 20))]):
        (folder / f"photo{i + 1}.png").write_bytes(png(*size, colour))
    if len(sys.argv) > 2:
        pathlib.Path(sys.argv[2]).write_bytes(pdf())
