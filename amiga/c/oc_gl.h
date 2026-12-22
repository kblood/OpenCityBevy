/* The 3D library as the game needs it: 11 calls. render/src/gl.rs says the same in Rust (trait Gl).
 * NOT COMPILED: no m68k compiler and no MiniGL kit was at hand. See ../STUDY.md.
 *
 * Floats cross as pointers to 32-bit IEEE numbers, never by value, so it does not matter whether the Rust side keeps
 * floats in FPU registers. All pointers are to fast RAM. No call is made from an interrupt or a second task. */
#ifndef OC_GL_H
#define OC_GL_H
#include <stdint.h>

typedef struct {
    float x, y, z;       /* metres; right-handed, y up */
    float u, v;          /* 1.0 is one repeat of the texture, v = 0 at the foot of a wall */
    uint8_t r, g, b, a;  /* light, or the colour itself with skin 0 */
} OcVertex;              /* 24 bytes, big-endian like everything here */

/* 0 when a screen with 16-bit colour, 16-bit depth and 3D could be opened. Asks for width x height, full screen. */
int32_t oc_gl_open(int32_t width, int32_t height);
void oc_gl_close(void);

/* One size of a texture, RGB565; level 0 is the largest and at most 256 x 256. Skin 0 is plain white. */
void oc_gl_texture(uint32_t id, uint32_t level, uint32_t size, const uint16_t *pixels);
/* The one array all quads come from. It must stay where it is until oc_gl_close. */
void oc_gl_vertices(const OcVertex *all, uint32_t count);

/* Matrices are 16 floats, column by column. Clears depth, and colour to the haze. */
void oc_gl_begin(const float *projection, const float *view, uint32_t haze_rgb, const float *fog_start_end);
void oc_gl_depth(int32_t on);
void oc_gl_skin(uint32_t id);
/* Places what follows; NULL ends it. */
void oc_gl_model(const float *matrix);
/* Quads run counter-clockwise seen from outside. */
void oc_gl_quads(uint32_t first_vertex, uint32_t vertex_count);
/* The 2D layer (map, texts) as one RGB565 picture with a key colour, drawn over the frame. */
void oc_gl_overlay(const uint16_t *pixels, int32_t x, int32_t y, uint32_t size);
/* Shows the picture. */
void oc_gl_end(void);
#endif
