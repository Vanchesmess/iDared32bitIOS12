/*
    SDL_uikit_main.c, placed in the public domain by Sam Lantinga  3/18/2019
*/

/* Include the SDL main definition header */
#include "SDL_main.h"

#if defined(__IPHONEOS__) || defined(__TVOS__)

#ifndef SDL_MAIN_HANDLED
#ifdef main
#undef main
#endif

/*
 * iOS 12 legacy host:
 * - Do not register the modern SwiftUI app picker or AVKit movie bridge.
 * - Rust's existing UIKit app picker is used when no SwiftUI picker is registered.
 * - In-game movie playback is temporarily unavailable on this legacy target.
 */
int
main(int argc, char *argv[])
{
    return SDL_UIKitRunApp(argc, argv, SDL_main);
}
#endif /* !SDL_MAIN_HANDLED */

#endif /* __IPHONEOS__ || __TVOS__ */

/* vi: set ts=4 sw=4 expandtab: */
