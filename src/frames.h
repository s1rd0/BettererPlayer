#pragma once
#include "common.h"

// The video callback publishes ownership, never waits for the UI or calls into VLC.
// A viewer can finish uploading the last frame even if the decoder has changed format.
struct Frame {
    unsigned width,height,pitch;
    BYTE* bytes;
    Frame(unsigned w,unsigned h,unsigned stride) :width(w),height(h),pitch(stride) {
        bytes=static_cast<BYTE*>(_aligned_malloc(size_t(stride)*((h+31)&~31u),64));
        if(!bytes)throw std::bad_alloc();
    }
    ~Frame(){_aligned_free(bytes);}
    Frame(const Frame&)=delete;
};
struct VideoMail {
    std::atomic<HWND> wnd=nullptr;
    std::atomic<double> firstFrame=0;
    mutable std::mutex guard;
    std::shared_ptr<Frame> latest;
    std::atomic_uint64_t produced=0;
    std::atomic_bool pending=false;
    struct Stream {
        VideoMail *parent;
        std::array<std::shared_ptr<Frame>,3> slots;
        explicit Stream(VideoMail* mail):parent(mail){}
    };
    void reset() {
        std::lock_guard lock(guard);latest.reset();pending=false;firstFrame=0;
    }
    std::shared_ptr<Frame> consume() {
        std::lock_guard lock(guard);pending=false;return std::exchange(latest,{});
    }
    static unsigned format(void** opaque,char* chroma,unsigned* w,unsigned* h,unsigned* pitches,unsigned* lines) noexcept {
        if(*w==0||*h==0||*w>16384||*h>16384||uint64_t(*w)*(*h)>34000000)return 0;
        try {
            auto s=std::make_unique<Stream>(static_cast<VideoMail*>(*opaque));
            memcpy(chroma,"RV32",4);pitches[0]=(*w*4+63)&~63u;lines[0]=(*h+31)&~31u;
            for(auto& slot:s->slots)slot=std::make_shared<Frame>(*w,*h,pitches[0]);
            *opaque=s.release();return 3;
        }catch(...){return 0;}
    }
    static void clean(void* p) noexcept {delete static_cast<Stream*>(p);}
    static void* lock(void* p,void** planes) noexcept {
        auto &slots=static_cast<Stream*>(p)->slots;
        // vmem writes synchronously between lock and display. At most one other
        // frame is in the mailbox and one is retained by the single reader.
        for(auto& slot:slots)if(slot.use_count()==1){*planes=slot->bytes;return &slot;}
        *planes=nullptr;return nullptr;
    }
    static void display(void* p,void* picture) noexcept {
        if(!picture)return;
        auto& mail=*static_cast<Stream*>(p)->parent;
        {
            std::lock_guard hold(mail.guard);
            if(mail.firstFrame.load(std::memory_order_relaxed)==0)mail.firstFrame=ticks();
            mail.latest=*static_cast<std::shared_ptr<Frame>*>(picture);++mail.produced;
        }
        if(!mail.pending.exchange(true))if(auto window=mail.wnd.load())PostMessageW(window,WM_NEW_FRAME,0,0);
    }
};
