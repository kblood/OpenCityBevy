/* oc_gl.h on MiniGL, for PiStorm3D (Pi 4, CM4) and BigMig 3Dx2 alike.
 * NOT COMPILED AND NOT RUN. Written against the MiniGL call names from memory of its headers; the first step on a real
 * machine is to compile this file and draw one triangle.
 *
 * Limits kept: textures of 256 or less, no stencil, no shaders, one texture at a time, 16-bit colour and depth. */
#include "oc_gl.h"
#include <proto/minigl.h>

#define SKINS 256
static GLuint names[SKINS];
static const OcVertex *vertices;
static int32_t wide, high;

int32_t oc_gl_open(int32_t width, int32_t height)
{
    if (!MiniGLOpen())
        return 1;
    mglChoosePixelDepth(16);
    mglChooseNumberOfBuffers(3);
    mglChooseWindowMode(GL_FALSE);
    if (!mglCreateContext(0, 0, width, height)) {
        MiniGLClose();
        return 2;
    }
    wide = width;
    high = height;
    glViewport(0, 0, width, height);
    glEnable(GL_CULL_FACE);
    glCullFace(GL_BACK);
    glDepthFunc(GL_LEQUAL);
    glShadeModel(GL_FLAT);
    glEnable(GL_TEXTURE_2D);
    glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
    glFogi(GL_FOG_MODE, GL_LINEAR);
    glEnable(GL_FOG);
    glGenTextures(SKINS, names);
    return 0;
}

void oc_gl_close(void)
{
    glDeleteTextures(SKINS, names);
    mglDeleteContext();
    MiniGLClose();
}

void oc_gl_texture(uint32_t id, uint32_t level, uint32_t size, const uint16_t *pixels)
{
    glBindTexture(GL_TEXTURE_2D, names[id]);
    if (level == 0) {
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, size > 8 ? GL_NEAREST_MIPMAP_NEAREST : GL_NEAREST);
    }
    /* If GL_UNSIGNED_SHORT_5_6_5 is missing, unpack to GL_UNSIGNED_BYTE here; it happens once, at start. The caller
     * sends levels down to 4 x 4; a library that wants 2 x 2 and 1 x 1 too must get them here. */
    glTexImage2D(GL_TEXTURE_2D, level, GL_RGB, size, size, 0, GL_RGB, GL_UNSIGNED_SHORT_5_6_5, pixels);
}

void oc_gl_vertices(const OcVertex *all, uint32_t count)
{
    (void)count;
    vertices = all;
    glVertexPointer(3, GL_FLOAT, sizeof(OcVertex), &all->x);
    glTexCoordPointer(2, GL_FLOAT, sizeof(OcVertex), &all->u);
    glColorPointer(4, GL_UNSIGNED_BYTE, sizeof(OcVertex), &all->r);
    glEnableClientState(GL_VERTEX_ARRAY);
    glEnableClientState(GL_TEXTURE_COORD_ARRAY);
    glEnableClientState(GL_COLOR_ARRAY);
}

void oc_gl_begin(const float *projection, const float *view, uint32_t haze, const float *fog)
{
    GLfloat c[4];
    c[0] = (haze >> 16 & 255) / 255.0f;
    c[1] = (haze >> 8 & 255) / 255.0f;
    c[2] = (haze & 255) / 255.0f;
    c[3] = 1.0f;
    glClearColor(c[0], c[1], c[2], 1.0f);
    glDepthMask(GL_TRUE);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    glFogfv(GL_FOG_COLOR, c);
    glFogf(GL_FOG_START, fog[0]);
    glFogf(GL_FOG_END, fog[1]);
    glMatrixMode(GL_PROJECTION);
    glLoadMatrixf(projection);
    glMatrixMode(GL_MODELVIEW);
    glLoadMatrixf(view);
}

void oc_gl_depth(int32_t on)
{
    if (on)
        glEnable(GL_DEPTH_TEST);
    else
        glDisable(GL_DEPTH_TEST);
    glDepthMask(on ? GL_TRUE : GL_FALSE);
}

void oc_gl_skin(uint32_t id)
{
    glBindTexture(GL_TEXTURE_2D, names[id]);
}

static int placed;
void oc_gl_model(const float *matrix)
{
    if (placed)
        glPopMatrix();
    placed = matrix != 0;
    if (placed) {
        glPushMatrix();
        glMultMatrixf(matrix);
    }
}

void oc_gl_quads(uint32_t first, uint32_t count)
{
    glDrawArrays(GL_QUADS, first, count);
}

void oc_gl_overlay(const uint16_t *pixels, int32_t x, int32_t y, uint32_t size)
{
    /* Skin SKINS-1 is the overlay; the key colour is black. */
    (void)pixels, (void)x, (void)y, (void)size;
    /* To be written on the machine: glTexSubImage2D into the last name, then one quad in an orthographic view. */
}

void oc_gl_end(void)
{
    mglSwitchDisplay();
}
