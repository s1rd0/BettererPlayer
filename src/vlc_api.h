#pragma once
#include "common.h"
#include <vlc/libvlc.h>
#include <vlc/libvlc_renderer_discoverer.h>
#include <vlc/libvlc_media.h>
#include <vlc/libvlc_media_player.h>
#include <vlc/libvlc_dialog.h>

// Use VideoLAN's signatures directly, while keeping the installed engine replaceable.
struct VlcApi {
    HMODULE module=nullptr;
    fs::path directory;
    VlcApi()=default;
    VlcApi(const VlcApi&)=delete;
    ~VlcApi(){if(module)FreeLibrary(module);}
    template<class P> void resolve(P& function,const char *name) {
        FARPROC p=GetProcAddress(module,name);
        static_assert(sizeof(p)==sizeof(P));
        if(!p)throw std::runtime_error(string("Brak funkcji ")+name+". Wymagany jest VLC 3.0 x64.");
        memcpy(&function,&p,sizeof(p));
    }
#define VLC_SYMBOLS(X) \
    X(get_version) \
    X(errmsg) \
    X(free) \
    X(new) \
    X(release) \
    X(set_user_agent) \
    X(media_new_path) \
    X(media_new_location) \
    X(media_release) \
    X(media_add_option) \
    X(media_get_mrl) \
    X(media_get_meta) \
    X(media_tracks_get) \
    X(media_tracks_release) \
    X(media_slaves_get) \
    X(media_slaves_release) \
    X(media_get_duration) \
    X(media_get_stats) \
    X(media_parse_with_options) \
    X(media_get_parsed_status) \
    X(media_parse_stop) \
    X(media_player_new) \
    X(media_player_release) \
    X(media_player_set_media) \
    X(media_player_play) \
    X(media_player_stop) \
    X(media_player_set_pause) \
    X(media_player_get_state) \
    X(media_player_get_length) \
    X(media_player_get_time) \
    X(media_player_set_time) \
    X(media_player_set_position) \
    X(media_player_get_position) \
    X(media_player_set_rate) \
    X(media_player_get_rate) \
    X(media_player_is_seekable) \
    X(media_player_can_pause) \
    X(media_player_next_frame) \
    X(media_player_add_slave) \
    X(media_player_get_chapter) \
    X(media_player_get_chapter_count) \
    X(media_player_set_chapter) \
    X(media_player_get_full_chapter_descriptions) \
    X(chapter_descriptions_release) \
    X(media_player_get_title_count) \
    X(media_player_set_title) \
    X(media_player_get_title) \
    X(media_player_navigate) \
    X(video_set_callbacks) \
    X(video_set_format) \
    X(video_set_format_callbacks) \
    X(video_get_size) \
    X(video_get_spu_description) \
    X(video_get_spu) \
    X(video_set_spu) \
    X(video_get_spu_delay) \
    X(video_set_spu_delay) \
    X(video_get_track_description) \
    X(video_get_track) \
    X(video_set_track) \
    X(video_set_adjust_int) \
    X(video_set_adjust_float) \
    X(video_set_deinterlace) \
    X(audio_get_track_description) \
    X(audio_get_track) \
    X(audio_set_track) \
    X(audio_set_volume) \
    X(audio_get_volume) \
    X(audio_set_mute) \
    X(audio_get_mute) \
    X(audio_set_delay) \
    X(audio_get_delay) \
    X(audio_output_device_enum) \
    X(audio_output_device_list_release) \
    X(audio_output_device_set) \
    X(audio_output_device_get) \
    X(audio_set_channel) \
    X(audio_get_channel) \
    X(track_description_list_release) \
    X(audio_equalizer_new) \
    X(audio_equalizer_new_from_preset) \
    X(audio_equalizer_get_preset_count) \
    X(audio_equalizer_get_preset_name) \
    X(audio_equalizer_get_band_count) \
    X(audio_equalizer_get_band_frequency) \
    X(audio_equalizer_get_preamp) \
    X(audio_equalizer_get_amp_at_index) \
    X(audio_equalizer_set_amp_at_index) \
    X(audio_equalizer_set_preamp) \
    X(audio_equalizer_release) \
    X(media_player_set_equalizer) \
    X(dialog_set_callbacks) \
    X(dialog_dismiss)
#define VLC_DECLARE(x) decltype(&::libvlc_##x) v_##x=nullptr;
    VLC_SYMBOLS(VLC_DECLARE)
#undef VLC_DECLARE
    void load(const fs::path& chosen={}) {
        if(module)return;
        directory=chosen.empty()?known(FOLDERID_ProgramFiles)/L"VideoLAN"/L"VLC":chosen;
        if(!directory.is_absolute()||!fs::is_directory(directory/L"plugins"))
            throw std::runtime_error("Nie znaleziono katalogu wtyczek VLC 3.0 x64.");
        auto dll=directory/L"libvlc.dll";
        module=LoadLibraryExW(dll.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
        if(!module)throw std::runtime_error("Nie można wczytać biblioteki libvlc.dll. Użyj VLC 3.0 x64.");
        resolve(v_get_version,"libvlc_get_version");
        if(!string_view(v_get_version()).starts_with("3.0."))
            throw std::runtime_error("Ta wersja odtwarzacza wymaga VLC z serii 3.0 x64.");
#define VLC_LOAD(x) resolve(v_##x,"libvlc_" #x);
        VLC_SYMBOLS(VLC_LOAD)
#undef VLC_LOAD
#undef VLC_SYMBOLS
    }
    wstring take(char *p) {
        if(!p)return {};auto s=wide(p);v_free(p);return s;
    }
    wstring version()const {return module?wide(v_get_version()):L"—";}
};
