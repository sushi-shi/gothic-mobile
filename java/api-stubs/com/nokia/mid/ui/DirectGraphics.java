package com.nokia.mid.ui;

import javax.microedition.lcdui.Image;

public interface DirectGraphics {
    int FLIP_HORIZONTAL = 8192;
    int FLIP_VERTICAL = 16384;
    int ROTATE_90 = 90;
    int ROTATE_180 = 180;
    int ROTATE_270 = 270;
    int TYPE_BYTE_1_GRAY = 1;
    int TYPE_BYTE_2_GRAY = 2;
    int TYPE_USHORT_4444_ARGB = 4444;
    int TYPE_USHORT_555_RGB = 555;
    int TYPE_USHORT_565_RGB = 565;
    int TYPE_INT_888_RGB = 888;
    int TYPE_INT_8888_ARGB = 8888;

    void drawImage(Image image, int x, int y, int anchor, int manipulation);

    void setARGBColor(int argbColor);

    int getAlphaComponent();

    int getNativePixelFormat();
}
