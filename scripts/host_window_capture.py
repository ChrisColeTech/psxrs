"""PrintWindow of a PID-verified HWND, including its own title bar. Never a screen copy."""
import ctypes as c
from ctypes import wintypes as w
import struct
import zlib

from host_window_win32 import bind, metadata, user

PW_RENDERFULLCONTENT, DIB_RGB_COLORS, BI_RGB = 2, 0, 0
MAX_PIXELS = 32_000_000
gdi = c.WinDLL('gdi32', use_last_error=True)
bind(user, 'GetDC', w.HDC, w.HWND)
bind(user, 'ReleaseDC', c.c_int, w.HWND, w.HDC)
bind(user, 'PrintWindow', w.BOOL, w.HWND, w.HDC, w.UINT)
bind(gdi, 'CreateCompatibleDC', w.HDC, w.HDC)
bind(gdi, 'DeleteDC', w.BOOL, w.HDC)
bind(gdi, 'SelectObject', w.HANDLE, w.HDC, w.HANDLE)
bind(gdi, 'DeleteObject', w.BOOL, w.HANDLE)
bind(gdi, 'GdiFlush', w.BOOL)


class Header(c.Structure):
    _fields_ = [('size', w.DWORD), ('width', w.LONG), ('height', w.LONG),
                ('planes', w.WORD), ('bits', w.WORD), ('compression', w.DWORD),
                ('image_bytes', w.DWORD), ('x', w.LONG), ('y', w.LONG),
                ('used', w.DWORD), ('important', w.DWORD)]


bind(gdi, 'CreateDIBSection', w.HBITMAP, w.HDC, c.POINTER(Header), w.UINT,
     c.POINTER(c.c_void_p), w.HANDLE, w.DWORD)


def png(width, height, bgra):
    rgba = bytearray(bgra)
    rgba[0::4], rgba[2::4] = bgra[2::4], bgra[0::4]
    rgba[3::4] = b'\xff' * (width * height)
    stride = width * 4
    raw = b''.join(b'\0' + rgba[y * stride:(y + 1) * stride] for y in range(height))
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack(
            '>I', zlib.crc32(kind + data) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack(
        '>IIBBBBB', width, height, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(
            b'IEND', b'')


def capture(hwnd, pid, path):
    info = metadata(hwnd, pid)
    left, top, right, bottom = info['rect']
    width, height = right - left, bottom - top
    if width <= 0 or height <= 0 or width * height > MAX_PIXELS:
        raise RuntimeError('invalid PrintWindow dimensions: %s' % info)
    dc = user.GetDC(hwnd)
    memory = gdi.CreateCompatibleDC(dc)
    header = Header(c.sizeof(Header), width, -height, 1, 32, BI_RGB)
    pixels = c.c_void_p()
    bitmap = gdi.CreateDIBSection(dc, c.byref(header), DIB_RGB_COLORS,
                                  c.byref(pixels), None, 0)
    previous = None
    try:
        if not dc or not memory or not bitmap or not pixels.value:
            raise c.WinError(c.get_last_error())
        previous = gdi.SelectObject(memory, bitmap)
        if not user.PrintWindow(hwnd, memory, PW_RENDERFULLCONTENT):
            raise RuntimeError('PrintWindow failed for owned HWND %d' % hwnd)
        gdi.GdiFlush()
        image = png(width, height, c.string_at(pixels, width * height * 4))
        with path.open('xb') as output:
            output.write(image)
        return dict(info, path=str(path), width=width, height=height)
    finally:
        if previous:
            gdi.SelectObject(memory, previous)
        if bitmap:
            gdi.DeleteObject(bitmap)
        if memory:
            gdi.DeleteDC(memory)
        if dc:
            user.ReleaseDC(hwnd, dc)
