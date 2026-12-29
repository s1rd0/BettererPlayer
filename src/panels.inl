    void show(Panel p,Box from={},int tab=0) {
        if(p==Panel::None){hidePanel();return;}
        if(mini)toggleMini();
        libraryMotion.direct(1);
        if(!from.valid()){
            if(p==Panel::Quick)from=gearRoot;
            else if(p==Panel::Queue)from=queueRoot;
            else if(p==Panel::Tracks)from=tab==1?tracksRoot.move(-42,0):tracksRoot;
            else if(p==Panel::Menu)from=menuRoot;
            else from=screen().center(48,34);
        }
        clickDeadline=0;edit=Field::None;focus={};recordingKey=-1;choice.clear();
        bool reverse=ui.panel==p&&ui.closing;
        if(!reverse)ui={};
        ui.panel=p;ui.closing=false;ui.anchor=from;ui.tab=tab;ui.rect=panelBounds(p);
        if(reverse)ui.motion.toward(1,now,ms(400));else ui.motion.open(now,ms(isModal(p)?418:400));
        for(auto id:{Scroll::Content,Scroll::Left,Scroll::Popup,Scroll::Places})scroll(id).pos=0;
        previousTab=tab;tabMotion.direct(1);testMotion.direct(1);tabFrom={};lastSection={};
        if(p==Panel::Tracks||p==Panel::Quick) {
            if(engine.mp)refreshTracks();
            if(tab==1&&p==Panel::Tracks){engine.refreshDevices();device=engine.currentDevice();}
        }
        if(p==Panel::Prefs){page=Page(clamp(tab,0,int(Page::About)));input(Field::PrefSearch).assign(L"");section=false;}
        if(p==Panel::Queue&&tab==0)scroll(Scroll::Content).pos=max(0.f,float(queue.index-3)*46);
        if(p==Panel::Queue&&tab==2&&active())chapters=engine.chapterInfo();
        if(p==Panel::Disc){optical=drives(true);drive=0;}
        if(p==Panel::Help)input(Field::HelpSearch).assign(L"");
        if(p==Panel::Network){edit=Field::URL;input(edit).assign(L"");input(Field::StreamTitle).assign(L"");}
        if(p==Panel::Jump){edit=Field::Jump;input(edit).assign(timestamp(displayTime,true),true);}
        if(p==Panel::Playlist){input(Field::PlaylistName).assign(L"");playlistFiles=queue.paths();edit=Field::PlaylistName;}
        if(p==Panel::Onboard){onboarding=tab;}
        if(p==Panel::Convert&&!exportJob.active()&&current()&&!isURL(current()->path)){convertInput=current()->path;convertOutput.clear();}
        if(p==Panel::Menu)scroll(Scroll::Popup).pos=0;
        blink=now;lastActivity=now;barsMotion.toward(1,now,ms(110));barHidden=false;
        changeHot({});invalidate();
    }
    void hidePanel(bool immediately=false) {
        if(ui.panel==Panel::Browse)folders.cancel();
        if(ui.panel==Panel::Onboard){prefs.set(P::welcome,1);dirty();}
        edit=Field::None;focus={};recordingKey=-1;choice.clear();
        if(immediately||!motion()||ui.panel==Panel::None)ui={};
        else {ui.closing=true;ui.motion.toward(0,now,ms(280));}
        lastActivity=now;changeHot({});invalidate();
    }
    void togglePopup(Panel p,Box origin,int tab=0) {
        if(ui.panel==p&&!ui.closing&&(p!=Panel::Tracks||ui.tab==tab)){hidePanel();return;}
        if(ui.panel==p&&!ui.closing){setTab(tab);return;}
        show(p,origin,tab);
    }
    void setTab(int tab) {
        if(tab==ui.tab)return;
        if(motion()&&output&&!ui.closing){
            auto b=ui.rect;
            bool prefsView=ui.panel==Panel::Prefs;
            tabFrom=findBox({prefsView?A::SettingsPage:A::Tab,tab});
            float left=prefsView?min(201.f,max(155.f,b.w*.235f))+10:2;
            lastSection={b.x+left,b.y+50,b.w-left-2,b.h-54};
            if(!tabFrom.valid())tabFrom=ui.anchor;
            graphics().rememberPage();
        }
        previousTab=ui.tab;ui.tab=tab;
        tabMotion.open(now,ms(ui.panel==Panel::Prefs?418:300));scroll(Scroll::Content).pos=0;
        edit=Field::None;choice.clear();focus={};section=false;
        if(ui.panel==Panel::Tracks&&tab==1){engine.refreshDevices();device=engine.currentDevice();}
        if(ui.panel==Panel::Queue&&tab==2&&active())chapters=engine.chapterInfo();
        if(ui.panel==Panel::Prefs)page=Page(tab);
        invalidate();
    }
    void confirm(wstring title,wstring body,wstring details,wstring name,Key accept) {
        prompt={std::move(title),std::move(body),std::move(details),std::move(name),accept,ui.panel};
        backTab=ui.tab;backAnchor=ui.anchor;
        show(Panel::Confirm);
    }
    void paintMenu(Box b) {
        struct Row {wchar_t icon;const wchar_t* name;Key key;const wchar_t* shortcut;};
        Row items[]={
            {0xe8a5,L"Otwórz plik…",{A::Browse,int(Purpose::Media)},L"Ctrl + O"},
            {0xe8b7,L"Otwórz folder…",{A::Browse,int(Purpose::Folder)},L"Ctrl + F"},
            {0xe968,L"Otwórz strumień sieciowy…",{A::Show,int(Panel::Network)},L"Ctrl + N"},
            {0xe958,L"Otwórz płytę…",{A::Show,int(Panel::Disc)},L"Ctrl + D"},
            {0xe714,L"Urządzenie przechwytujące…",{A::Show,int(Panel::Capture)},L"Ctrl + C"},
            {0xe8ab,L"Konwertuj…",{A::Show,int(Panel::Convert)},L"Ctrl + R"},
            {0xe81c,L"Ostatnio otwierane",A::OpenRecent,nullptr},
            {0xe77b,L"Profil",A::Profile,nullptr},
            {0xe765,L"Skróty klawiaturowe",A::Hotkeys,L""},
            {0xe790,L"Dostosuj odtwarzacz",{A::Preferences,int(Page::Glass)},L""},
            {0xe713,L"Preferencje",{A::Preferences,int(Page::General)},L"Ctrl + P"},
            {0xe946,L"O programie",A::About,L"Shift + F1"}
        };
        auto& g=graphics();g.shadow(b);g.fill(b,0x191919,10);g.stroke(b,0x303030,10,.6f);
        float start=beginScroll(Scroll::Popup,b.pad(6),48.f*std::size(items));
        int i=0;
        for(auto& row:items) {
            Box r{b.x+6,start+i*48,b.w-12,47};++i;
            if(!clipBox.intersect(r).valid())continue;
            float k=react(row.key,r);wstring label=row.name;
            if(row.key.a==A::Profile)label+=L" ("+profileLabel(prefs[P::profile])+L")";
            g.glyph(row.icon,{r.x+6,r.y,34,r.h},19,blend(0xab967e,accent,k));
            float right=row.shortcut&&*row.shortcut?100.f:36.f;
            g.text(label,{r.x+46,r.y,r.w-right-46,r.h},14,blend(0xc0c0c0,0xffffff,k));
            if(!row.shortcut)chevron({r.r()-37,r.y,27,r.h},false);
            else g.text(shortcutLabel(row.key,row.shortcut),r.pad(14,0),13,0x979797,Right);
        }
        endScroll(Scroll::Popup);
    }
    float panelHeading(Box b,float y,wstring_view s,Key plus={},Key another={}) {
        auto& g=graphics();g.text(s,{b.x+27,y,b.w-118,44},14,0x949494);
        if(plus)glyphButton(plus,{b.r()-57,y+6,32,32},plus.a==A::RefreshDevices?0xe72c:0xe710,plus.a==A::RefreshDevices?L"Odśwież urządzenia":L"Dodaj",16);
        if(another)glyphButton(another,{b.r()-98,y+6,32,32},0xe70f,L"Dopasuj napisy do kolejki",16);
        return y+44;
    }
    void trackLine(Key key,Box r,wstring_view name,bool on) {
        auto& g=graphics();float k=react(key,r,wstring(name));
        if(on)g.checkmark({r.x+6,r.y,32,r.h},accent);
        g.text(name,{r.x+48,r.y,r.w-61,r.h},14,blend(on?0xe7e7e7:0xafafaf,0xffffff,k));
    }
    void paintTracks(Box b) {
        auto& g=graphics();
        tabs({b.x+8,b.y,b.w-16,50},{L"Obraz",L"Dźwięk",L"Napisy"},ui.tab,{0xe8b2,0xe767,0xe7f0});
        TrackKind kind=ui.tab==0?TrackKind::Video:ui.tab==1?TrackKind::Audio:TrackKind::Sub;
        auto& rows=tracks[int(kind)];
        int sel=selected[int(kind)];
        float count=float(max<size_t>(1,rows.size()));
        auto external=std::count_if(rows.begin(),rows.end(),[](auto& t){return !t.external.empty();});
        float extra=ui.tab==1?max(1.f,float(engine.devices.size()))*44+88:ui.tab==2?(external?48.f:92.f):34.f;
        float h=44+count*44+21+44+extra+12;
        Box content{b.x,b.y+56,b.w,b.h-123};
        float y=beginScroll(Scroll::Content,content,h);
        y=panelHeading(b,y,ui.tab==2&&external?L"Napisy":L"Ścieżki w pliku");
        if(rows.empty()){
            g.text(active()?L"Brak dostępnych ścieżek":L"Nie otwarto pliku",{b.x+60,y,b.w-86,44},14,0x868686);y+=44;
        }else for(auto &t:rows){
            if(ui.tab==2&&!t.external.empty())continue;
            trackLine({A::SetTrack,int(kind),t.id},{b.x+12,y,b.w-26,43},t.name,t.id==sel);y+=44;
        }
        y+=12;separator({b.x+20,y,b.w-40,1});y+=9;
        if(ui.tab==2){
            y=panelHeading(b,y,L"Napisy zewnętrzne",A::AddSub,A::StartMatch);
            if(external){
                for(auto& t:rows)if(!t.external.empty()){
                    trackLine({A::SetTrack,int(kind),t.id},{b.x+12,y,b.w-26,43},t.name,t.id==sel);y+=44;
                }
            }else{
                button(A::AddSub,{b.x+24,y+3,b.w-48,34},L"Dodaj plik napisów…",false,true,0xe8b7);
                y+=44;
            }
            y+=10;
            syncLine({b.x+24,y,b.w-48,38},P::subDelay);
        }else if(ui.tab==1){
            y=panelHeading(b,y,L"Urządzenie wyjściowe",A::RefreshDevices);
            if(engine.devices.empty()) {
                g.text(L"Domyślne urządzenie systemu",{b.x+60,y,b.w-75,44},14,0x9c9c9c);y+=44;
            }
            for(int i=0;i<int(engine.devices.size());i++) {
                auto& d=engine.devices[i];trackLine({A::Output,i},{b.x+12,y,b.w-26,43},d.name,d.id==device);y+=44;
            }
            button(A::AddAudio,{b.x+24,y+5,b.w-48,34},L"Dodaj plik audio…",false,true,0xe8b7);y+=50;
            syncLine({b.x+24,y,b.w-48,38},P::audioDelay);
        }else {
            y=panelHeading(b,y,L"Dopasowanie obrazu");
            combo({A::Select,int(P::fit)},{b.x+24,y,b.w-48,34},optionLabel(P::fit,prefs[P::fit]));
        }
        endScroll(Scroll::Content);
        int target=int(ui.tab==0?Page::Video:ui.tab==1?Page::Sound:Page::Subs);
        button({A::Preferences,target},{b.x+20,b.b()-52,b.w-40,32},L"Pokaż preferencje");
    }
    void syncLine(Box b,P p) {
        auto& g=graphics();g.text(L"Opóźnienie",{b.x,b.y,b.w-178,b.h},14,0xbcbcbc);
        glyphButton({A::Adjust,int(p),-50},{b.r()-162,b.cy()-16,32,32},0xe738,L"Zmniejsz o 50 ms",14);
        Box mid{b.r()-126,b.cy()-16,90,32};
        react({A::Setting,int(p),0},mid,L"Wyzeruj opóźnienie");
        g.fill(mid,0x090909,4,.65f);g.text(signedNumber(prefs[p])+L" ms",mid,13,0xcacaca,Center);
        glyphButton({A::Adjust,int(p),50},{b.r()-32,b.cy()-16,32,32},0xe710,L"Zwiększ o 50 ms",14);
    }
    void paintQueue(Box b) {
        auto& g=graphics();tabs({b.x+6,b.y,b.w-12,50},{L"Kolejka",L"Zakładki",L"Rozdziały"},ui.tab,{0xe90b,0xe734,0xe8fd});
        auto row=Box{b.x+20,b.y+66,b.w-40,34};
        if(ui.tab==0){
            i64 total=0;int knownCount=0;
            for(auto& item:queue.items){
                if(item.duration<=0){auto it=cache.find(item.path);if(it!=cache.end())item.duration=it->second.duration;}
                if(item.duration>0){total+=item.duration;++knownCount;}
            }
            wstring count=to_wstring(queue.count())+L" poz.";
            if(total>0&&knownCount==queue.count())count+=L"  ·  "+timestamp(total);
            g.text(count,{row.x+4,row.y,row.w-203,34},13,0x969696);
            float x=row.r()-32;
            iconButton({A::Browse,int(Purpose::Enqueue)},{x,row.y,32,32},"add",L"Dodaj do kolejki");
            glyphButton(A::ClearQueue,{x-40,row.y,32,32},0xe738,L"Wyczyść kolejkę",15,false,queue.count()>0);
            iconButton(A::Shuffle,{x-84,row.y,32,32},"shuffle",L"Odtwarzanie losowe",prefs[P::shuffle]!=0);
            iconButton(A::Repeat,{x-124,row.y,32,32},"repeat",L"Powtarzanie",prefs[P::repeat]!=0);
            if(prefs[P::repeat]==2)g.text(L"1",{x-106,row.y+15,14,15},10,accent,Center,700);
            glyphButton(A::Sort,{x-164,row.y,32,32},0xe8cb,L"Sortuj według nazwy",16,sortDesc);
            Box list{b.x+9,row.b()+9,b.w-18,b.b()-row.b()-78};
            float start=beginScroll(Scroll::Content,list,queue.count()*46.f);
            if(!queue.count()){
                g.text(L"Kolejka jest pusta",list.center(list.w,30).move(0,-29),15,0x989898,Center);
                button({A::Browse,int(Purpose::Media)},list.center(173,35).move(0,22),L"Otwórz plik",true,true,0xe8b7);
            }
            for(int i=max(0,int((list.y-start)/46));i<queue.count();i++){
                Box item{list.x+3,start+i*46,list.w-13,45};if(item.y>=list.b())break;
                auto& file=queue.items[i];
                auto t=preview(file.path,false);
                if(file.duration<0&&t&&t->duration>0)file.duration=t->duration;
                bool on=i==queue.index;
                float k=react({A::QueueItem,i},item,file.name);
                bool hovered=item.has(mx,my)&&list.has(mx,my);
                Box handle{item.x+2,item.y,32,item.h};
                hit({A::Drag,i},handle,L"Przeciągnij, aby zmienić kolejność",false);
                if(dragging&&dragTarget==i)g.fill({item.x,pressed.key.i<i?item.b()-1:item.y,item.w,2},accent);
                if(prefs[P::queueNumbers])g.text(to_wstring(i+1),handle,12,on?accent:0x858585,Center);
                else if(on&&playing())g.glyph(0xe768,handle,15,accent);
                else for(int j:{-2,2})g.fill({handle.cx()-6,handle.cy()+j,12,1},on?accent:0x909090);
                g.text(file.name,{item.x+43,item.y,item.w-121,item.h},14,on?accent:blend(0xbcbcbc,0xffffff,k));
                if(hovered&&!dragging){
                    glyphButton({A::Favorite,i},{item.r()-68,item.y+6,30,32},0xe734,L"Ulubione",14,
                        std::find(prefs.favorites.begin(),prefs.favorites.end(),file.path)!=prefs.favorites.end());
                    glyphButton({A::Remove,i},{item.r()-33,item.y+6,30,32},0xe711,L"Usuń z kolejki",13);
                }else g.text(file.duration>0?timestamp(file.duration):L"—",item.pad(8,0),13,0x999999,Right);
            }
            endScroll(Scroll::Content);
            separator({b.x+18,b.b()-66,b.w-36,1});
            button(A::LoadPlaylist,{b.x+19,b.b()-49,112,32},L"Wczytaj",false,true,0xe8b7);
            button(A::SavePlaylist,{b.x+141,b.b()-49,b.w-160,32},L"Zapisz listę…",false,queue.count()>0,0xe74e);
        }else if(ui.tab==1){
            editor(Field::MarkName,{row.x,row.y,row.w-48,34},L"Nazwa zakładki");
            glyphButton(A::AddMark,{row.r()-36,row.y,36,34},0xe710,L"Dodaj zakładkę",16,false,duration>0);
            int n=current()?int(current()->marks.size()):0;Box list{b.x+14,row.b()+16,b.w-28,b.b()-row.b()-44};
            float y=beginScroll(Scroll::Content,list,n*46.f);
            if(!n)g.text(L"Brak zakładek w tej sesji",list,14,0x888888,Center);
            for(int i=0;i<n;++i){
                auto& mark=current()->marks[i];Box item{list.x,y+i*46,list.w-8,43};if(!item.intersect(list).valid())continue;
                react({A::Mark,i},item);
                g.text(timestamp(mark.time),{item.x+7,item.y,72,43},13,accent);g.text(mark.name,{item.x+84,item.y,item.w-122,43},14,0xcccccc);
                glyphButton({A::RemoveMark,i},{item.r()-35,item.y+5,31,32},0xe711,L"Usuń zakładkę",13);
            }
            endScroll(Scroll::Content);
        }else{
            int n=active()?int(chapters.size()):0;int chapter=active()?engine.chapter():-1;
            Box list{b.x+14,b.y+65,b.w-28,b.h-87};
            float start=beginScroll(Scroll::Content,list,n*46.f);
            if(n<=0)g.text(L"Brak rozdziałów w tym pliku",list,14,0x888888,Center);
            for(int i=max(0,int((list.y-start)/46));i<n;++i){
                Box item{list.x,start+i*46,list.w-8,43};if(item.y>=list.b())break;
                auto& chapterEntry=chapters[i];bool on=i==chapter;
                auto k=react({A::Chapter,i},item,chapterEntry.name);
                if(on)g.checkmark({item.x+2,item.y,32,item.h},accent);
                else g.text(to_wstring(i+1),{item.x+2,item.y,32,item.h},12,0x858585,Center);
                g.text(chapterEntry.name,{item.x+40,item.y,item.w-121,item.h},14,blend(on?accent:0xbcbcbc,0xffffff,k));
                if(chapterEntry.start>=0)g.text(timestamp(chapterEntry.start),item.pad(8,0),13,0x999999,Right);
            }
            endScroll(Scroll::Content);
        }
    }
