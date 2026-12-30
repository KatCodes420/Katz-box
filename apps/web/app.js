const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
const API_BASE = (window.KATZBOX_API_BASE ||
  `${window.location.protocol}//${window.location.hostname}:3000`).replace(/\/+$/, "");
const API_WS_BASE = API_BASE.replace(/^https:/i, "wss:").replace(/^http:/i, "ws:");

let authUser = null;
let creatorChannelData = null;
let creatorChannelSection = "Posts";
let channelVideosData = [];
let channelGamesData = [];
let channelGamesLoadedKey = "";
let channelGamesLoadingKey = "";
let channelGamesRequestId = 0;
let channelGamesError = "";
let channelGamesActivityData = [];
let channelGamesActivityKey = "";
let channelGamesActivityLoadingKey = "";
let channelGamesActivityRequestId = 0;
let channelGamesActivityError = "";
let channelGamesAchievementsData = [];
let channelGamesAchievementsError = "";
let channelGamesProgressionData = null;
let channelGamesProgressionError = "";
let channelGamesSeasonBadgesData = [];
let channelGamesSeasonBadgesError = "";
let profileCosmeticsData = [];
let profileCosmeticsLoadedKey = "";
let profileCosmeticsLoadingKey = "";
let profileCosmeticsRequestId = 0;
let profileCosmeticsError = "";
let profileStyleData = null;
let profileStyleLoadedKey = "";
let profileStyleLoadingKey = "";
let profileStyleError = "";

const DEFAULT_PROFILE_STYLE = {
  display_name_font: "default",
  display_name_effect: "solid",
  name_color: "#F0F1F4",
  gradient_start: "#65BAFF",
  gradient_end: "#B9F36B",
  prism_color_1: "#FF4FD8",
  prism_color_2: "#9B5CFF",
  prism_color_3: "#4DB7FF",
  prism_color_4: "#53E0C1",
  prism_color_5: "#FFE071",
  profile_theme: "dark",
  profile_effect: "none"
};
let channelLibraryCategory = "all";
let channelLibrarySort = "newest";
let channelVideosKey = "";
let channelVideosLoading = false;
let creatorAnalyticsData = null;
let creatorAnalyticsLoadedKey = "";
let creatorAnalyticsFailedKey = "";
let creatorAnalyticsLoadingKey = "";
let creatorAnalyticsError = "";
let creatorAnalyticsDays = 30;
let creatorAnalyticsRequestId = 0;
let channelVideosError = "";
let shortsData = [];
let discoveryVideosData = [];
let discoveryVideosLoading = false;

let shortsLoading = false;
let shortsObserver = null;
let activeSocialVideo = null;

let unreadNotificationCount = 0;
const seed=[
{id:1,name:"Mira Chen",handle:"@miracodes",time:"12 min",avatar:"M",text:"Finally shipped the tiny Rust service I've been tinkering with for a month. 4MB binary, zero framework magic, and a very happy little crab. 🦀\n\nWrite software that feels good to maintain.",tags:"#rust #opensource",likes:42,replies:8,note:"This benchmark compares release builds on the same x86_64 machine. Results and methodology are linked in the project README.",media:"🦀"},
{id:2,name:"Studio North",handle:"@studionorth",time:"38 min",avatar:"S",text:"A few frames from our slow-living workspace study. Natural light, useful objects, and room to think.",tags:"#design #photography",likes:128,replies:14,media:"🏡"},
{id:3,name:"Theo Park",handle:"@theopark",time:"1 hr",avatar:"T",text:"A reminder that a good community is one where beginners can ask the obvious question without feeling silly.",tags:"#community",likes:76,replies:19},
{id:4,name:"Pixel Orchard",handle:"@pixelorchard",time:"2 hr",avatar:"P",text:"Made a tiny open-source pixel editor this weekend. No account, no cloud, just pixels. Feedback welcome!",tags:"#indiedev #opensource",likes:31,replies:5,media:"🎨"}
];
let posts=JSON.parse(localStorage.getItem("kb_posts")||"null")||seed;
let followingPosts=[], followingFeedLoading=false, followingFeedError="";
let followingFeedRequestId = 0;
let serverLikedIds=new Set(), serverSavedIds=new Set(), serverRepostedIds=new Set(), serverSavedPosts=[];
let saved=JSON.parse(localStorage.getItem("kb_saved")||"[]"), messages=["Hey! Did you get a chance to look at the new mockups?","I did — the spacing feels much calmer now. Nice work.","Thank you! I'll push the update tonight."], tab="Home",feed="Following",activeChat="Mira Chen",commentSort="Top",votes={},collapsed={},settings={video:true,ai:true,discovery:false,stories:true,notes:true,shorts:false,strict:false};
const persist=()=>{localStorage.setItem("kb_posts",JSON.stringify(posts));localStorage.setItem("kb_saved",JSON.stringify(saved))};
let playlistLibrary = [];
let activePlaylistData = null;
let activePlaylistId = null;
let playlistPlaybackQueue = [];
let playlistPlaybackIndex = -1;
const MEDIA_DOCK_STORAGE_KEY = "kb_media_dock_last_v1";
let liveMine = [], livePublic = [], liveUpcoming = [];
let liveReminderIds = new Set();
let liveDiscoverItems = [];
let liveDiscoverTotal = 0, liveDiscoverPages = 0, liveDiscoverPage = 1;
let liveDiscoverQuery = "", liveDiscoverCategory = "", liveDiscoverSort = "trending";
let liveDiscoverLoading = false, liveDiscoverError = "";
let liveDiscoverySearchTimer = null, liveDiscoveryRequestId = 0;
let liveLoading = false, liveLoaded = false, liveError = "";
let liveOneTimeCredentials = null, liveHls = null;
let liveRoomSocket = null, liveRoomTimers = [], liveBttvEmotes = null;
let liveChatModeration = {
  broadcastId: 0, currentUserId: 0, canModerate: false,
  isOwner: false, protectedUserIds: new Set(), restriction: null
};
let liveChatRestrictionTimer = null;
let liveDiscoveryTimer = null;
let liveWatchActive = false, liveWatchVisibilityHandler = null;
let liveReactionBusy = false;
let watchSearchQuery = "";
let watchSearchType = "all";
let watchSearchTimer = null;
let watchSearchRequestId = 0;
let watchSearchResults = {videos: [], live: [], music: [], playlists: []};
let watchSearchErrors = {videos: "", live: "", music: "", playlists: ""};
let watchDiscoveryResults = {videos: [], live: [], music: [], playlists: []};
let watchDiscoveryErrors = {videos: "", live: "", music: "", playlists: ""};



const WATCH_NAV_TABS = new Set([
  "Watch","Explore","Shorts","Music","Live","Playlists","Playlist"
]);
function primaryNavTab(value){
  return WATCH_NAV_TABS.has(value) ? "Watch" : value;
}
function go(t){
  tab=t;
  $$(".nav,.mobile-nav button").forEach(b=>
    b.classList.toggle("active",b.dataset.tab===primaryNavTab(tab))
  );
  render();
}
function header(title,sub,action=""){return `<div class="page-head"><div><h1>${title}</h1><div class="sub">${sub}</div></div>${action}</div>`}
const COSMETIC_STYLE_KEYS = new Set([
  "avatar-frame-first-steps",
  "avatar-frame-gamer-starter",
  "profile-banner-explorer",
  "nameplate-marathoner",
  "badge-completionist",
  "badge-achievement-hunter",
  "badge-collector",
  "avatar-decoration-neon-halo",
  "avatar-decoration-orbiting-rings",
  "avatar-decoration-celestial-crown",
  "avatar-decoration-pixel-sparks",
  "avatar-decoration-floral-wreath",
  "avatar-decoration-electric-aura"
]);

function cosmeticStyleClass(value) {
  return COSMETIC_STYLE_KEYS.has(value) ? value : "";
}

function avatarDecorationMarkup(user) {
  const style = cosmeticStyleClass(user?.avatar_decoration_style);
  if (!style.startsWith("avatar-decoration-")) return "";
  return `<span class="avatar-decoration-layer ${style}" aria-hidden="true"></span>`;
}

function socialAvatarMarkup(user, extraClass = "") {
  const frame = cosmeticStyleClass(user?.avatar_frame_style);
  const label = String(user?.name || user?.display_name || user?.username || "K");
  const fallback = user?.avatar || label.slice(0, 1).toUpperCase() || "K";
  const image = user?.avatar_url
    ? `<img src="${esc(user.avatar_url)}" alt="" loading="lazy">`
    : esc(fallback);
  const badges = user?.profile_badge_icons
    ? `<span class="social-avatar-badges">${esc(user.profile_badge_icons)}</span>`
    : "";

  return `<span class="social-avatar-wrap">
    <span class="avatar social-avatar ${esc(extraClass)} ${frame}">${image}</span>
    ${avatarDecorationMarkup(user)}
    ${badges}
  </span>`;
}

function socialNameplateMarkup(user) {
  if (!user?.nameplate_name) return "";
  const style = cosmeticStyleClass(user?.nameplate_style);
  return `<span class="social-nameplate ${style}">${esc(user.nameplate_name)}</span>`;
}

const PROFILE_NAME_FONTS = new Set([
  "default", "sleek", "rounded", "pixel", "gothic", "handwritten",
  "arcade", "terminal", "elegant", "comic", "condensed", "display"
]);
const PROFILE_NAME_EFFECTS = new Set([
  "solid", "gradient", "neon", "toon", "pop", "gummy", "prism"
]);
const PROFILE_THEMES = new Set([
  "dark", "midnight", "aurora", "sakura", "ember", "ocean"
]);
const PROFILE_EFFECTS = new Set([
  "none", "aurora", "stardust", "electric_pulse",
  "floating_stars", "falling_petals", "drifting_embers"
]);

function validProfileHex(value) {
  return typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value);
}

function profileNameClass(user = {}) {
  const font = PROFILE_NAME_FONTS.has(user.display_name_font)
    ? user.display_name_font : "default";
  const effect = PROFILE_NAME_EFFECTS.has(user.display_name_effect)
    ? user.display_name_effect : "solid";
  return `profile-name profile-name-font-${font} profile-name-effect-${effect}`;
}

function profileNameStyle(user = {}) {
  const values = {
    "--profile-name-color": user.name_color,
    "--profile-gradient-start": user.gradient_start,
    "--profile-gradient-end": user.gradient_end,
    "--profile-prism-1": user.prism_color_1,
    "--profile-prism-2": user.prism_color_2,
    "--profile-prism-3": user.prism_color_3,
    "--profile-prism-4": user.prism_color_4,
    "--profile-prism-5": user.prism_color_5
  };
  const defaults = {
    "--profile-name-color": "#F0F1F4",
    "--profile-gradient-start": "#65BAFF",
    "--profile-gradient-end": "#B9F36B",
    "--profile-prism-1": "#FF4FD8",
    "--profile-prism-2": "#9B5CFF",
    "--profile-prism-3": "#4DB7FF",
    "--profile-prism-4": "#53E0C1",
    "--profile-prism-5": "#FFE071"
  };
  return Object.entries(values).map(([key, value]) =>
    `${key}:${validProfileHex(value) ? value : defaults[key]}`
  ).join(";");
}

function profileThemeClass(user = {}) {
  const theme = PROFILE_THEMES.has(user.profile_theme)
    ? user.profile_theme : "dark";
  return `profile-theme-${theme}`;
}

function profileEffectClass(user = {}) {
  const effect = PROFILE_EFFECTS.has(user.profile_effect)
    ? user.profile_effect : "none";
  return `profile-effect-${effect}`;
}

function formatPostTimestamp(value, fallback = "") {
  if (!value) return fallback || "Time unavailable";

  const date = new Date(value);
  if (!Number.isFinite(date.getTime())) {
    return fallback || "Time unavailable";
  }

  const seconds = Math.round((date.getTime() - Date.now()) / 1000);
  const distance = Math.abs(seconds);
  if (distance < 45) return "now";

  const relative = new Intl.RelativeTimeFormat(undefined, {
    numeric: "auto"
  });

  if (distance < 3600) {
    return relative.format(Math.round(seconds / 60), "minute");
  }
  if (distance < 86400) {
    return relative.format(Math.round(seconds / 3600), "hour");
  }
  if (distance < 7 * 86400) {
    return relative.format(Math.round(seconds / 86400), "day");
  }

  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short"
  }).format(date);
}

function postCard(p) {
  const postUsername = String(p.handle || "").replace(/^@/, "").toLowerCase();
  const isOwnPost = !!authUser?.username &&
    postUsername === authUser.username.toLowerCase();

  const authorStyle = { ...p };
  if (isOwnPost) {
    const ownStyle = {
      ...DEFAULT_PROFILE_STYLE,
      ...(authUser || {}),
      ...(profileStyleData || {})
    };
    for (const key of Object.keys(DEFAULT_PROFILE_STYLE)) {
      if (authorStyle[key] == null || authorStyle[key] === "") {
        authorStyle[key] = ownStyle[key];
      }
    }
  }

  return `<article class="post" id="post${p.id}">
    ${p.reposted_by ? `<div class="repost-attribution">↻ ${esc(p.reposted_by_display_name || p.reposted_by)} reposted</div>` : ""}
    <div class="post-head">
      ${socialAvatarMarkup(authorStyle)}
      <div class="post-author-block">
        <div class="post-author-line">
          <button class="post-author profile-link ${profileNameClass(authorStyle)}" style="${profileNameStyle(authorStyle)}" data-profile="${esc(String(p.handle || "").replace(/^@/, ""))}">${esc(p.name)}</button>
          ${socialNameplateMarkup(p)}
        </div>
        <div class="handle">${esc(p.handle)} · <time datetime="${esc(p.created_at || "")}">${esc(formatPostTimestamp(p.created_at, p.time))}</time>${p.edited ? " · edited" : ""}</div>
      </div>
      <span class="time">•••</span>
    </div>
    <div class="post-body">${esc(p.text)} <span class="tag">${p.tags || ""}</span></div>
    ${p.quoted_post_id ? `<div class="quoted-post"><div class="quoted-author">${esc(p.quoted_name || "Original author")} · ${esc(p.quoted_handle || "")}</div><div class="quoted-text">${esc(p.quoted_text || "Original post unavailable")}</div></div>` : ""}
    ${p.media ? `<div class="post-media">${p.media}</div>` : ""}
    ${p.note && settings.notes ? `<div class="note"><b>✳ Community context</b>Readers added context they thought people might want to know.<br>${p.note}<button data-note="${p.id}">Helpful? <span>${p.helpful || 12}</span></button></div>` : ""}
    <div class="post-actions">
      <button data-comment="${p.id}">◯ ${p.replies} replies</button>
      <button data-like="${p.id}" class="${p._server && serverLikedIds.has(Number(p.id)) ? "active" : ""}">${p._server && serverLikedIds.has(Number(p.id)) ? "♥" : "♡"} ${p.likes || 0}</button>
      <button data-save="${p.id}">${(p._server ? serverSavedIds.has(Number(p.id)) : saved.includes(p.id)) ? "▣ Saved" : "▧ Save"}</button>
      <button data-quote="${p.id}">❞ Quote</button>
      <button data-repost="${p.id}" class="${p._server && serverRepostedIds.has(Number(p.id)) ? "active" : ""}">${p._server && serverRepostedIds.has(Number(p.id)) ? "↻ Undo repost" : "↻ Repost"}${p._server && p.reposts ? ` ${p.reposts}` : ""}</button>
      <button data-edit="${p.id}">✎ Edit</button>
      <button data-share="${p.id}">↗ Share</button>
    </div>
  </article>`;
}
function esc(s){return String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]))}
function home(){
  let list=feed==="Pulse"?[...posts].reverse():posts;
  let feedContent;

  if(feed==="Following"){
    if(!authUser){
      feedContent='<div class="empty">Sign in to see posts from people you follow.<br><button class="primary" id="followingSignIn" style="margin-top:12px">Sign in</button></div>';
    }else if(followingFeedLoading){
      const cached = followingPosts.length ? followingPosts : posts;
      feedContent = `<div class="feed-loading-note">Refreshing your Following feed…</div>` +
        (cached.length
          ? cached.map(postCard).join("")
          : '<div class="empty">Loading posts…</div>');
    }else if(followingFeedError){
      const cached = followingPosts.length ? followingPosts : posts;
      feedContent = `<div class="empty">${esc(followingFeedError)}<br><button class="soft" id="retryFollowing" style="margin-top:12px">Try again</button></div>` +
        cached.map(postCard).join("");
    }else if(followingPosts.length){
      feedContent=followingPosts.map(postCard).join("");
    }else{
      feedContent='<div class="empty">Your Following feed is quiet.<br>Visit Explore, find people whose posts you enjoy, and follow them. Your posts will appear here too.</div>';
    }
  }else{
    feedContent=list.map(postCard).join("");
  }

  return `${header("A little less noise.","Your people. Your pace. Your feed.",'<button class="soft" id="newFeed">＋ Custom feed</button>')}<div class="tabs">${["Following","Pulse","Tech","Design","Gaming"].map(x=>`<button class="tab ${feed===x?"active":""}" data-feed="${x}">${x==="Pulse"?"◉ ":""}${x}</button>`).join("")}</div>${settings.stories?`<div class="stories">${["Your story","Mira","Theo","Nadia","Studio N.","Pixel"].map((x,i)=>`<button class="story" data-story="${x}"><div class="story-ring"><div>${["＋","M","T","N","S","P"][i]}</div></div>${x}</button>`).join("")}</div>`:""}<div class="composer"><div class="compose-row">${socialAvatarMarkup(authUser, "me")}<textarea id="composeText" placeholder="Share something worth sharing…"></textarea></div><div class="compose-bottom"><span>◉ Thoughtful by default</span><button class="primary" id="publish">Post</button></div></div><div id="feedPosts">${feedContent}</div>`;
}


async function playlistApi(path, options={}) {
  const headers = {
    "Accept": "application/json",
    ...(options.headers || {})
  };

  if (options.body && !(options.body instanceof FormData)) {
    headers["Content-Type"] = "application/json";
  }

  const response = await fetch(API_BASE + path, {
    credentials: "include",
    ...options,
    headers
  });

  const data = await response.json().catch(() => ({}));

  if (!response.ok) {
    throw new Error(data.error || data.message || "Playlist request failed.");
  }

  return data;
}

function playlistCard(p) {
  return `<article class="playlist-card">
    <div class="playlist-card-icon">${p.playlist_type === "music" ? "♫" : p.playlist_type === "video" ? "▷" : "▤"}</div>
    <div class="playlist-card-info">
      <h3>${esc(p.title)}</h3>
      <p class="sub">${esc(p.playlist_type)} · ${esc(p.visibility)} · ${Number(p.item_count)||0} items</p>
      <p class="sub">${esc(p.description || "")}</p>
      <small>${Number(p.follower_count)||0} followers</small>
    </div>
    <button class="soft" data-playlist-open="${p.id}">Open</button>
  </article>`;
}

function playlists() {
  return `${header("Playlists", "Build collections of music, videos, and everything you create.",
    '<button class="primary" id="playlistCreate">＋ Create playlist</button>')}
    <div id="playlistLibrary">
      <div class="empty">Loading your playlists…</div>
    </div>`;
}



function playlistQueuePanel() {
  if (!playlistPlaybackQueue.length) return "";

  const rows = playlistPlaybackQueue.map((item, index) => {
    const current = index === playlistPlaybackIndex;
    const played = index < playlistPlaybackIndex;
    const typeLabels = {
      track: "AUDIO",
      video: "VIDEO",
      music_video: "MUSIC VIDEO"
    };
    const label = typeLabels[item.content_type] || "MEDIA";
    const title = item.title || "Untitled item";
    const state = current ? "NOW PLAYING" : played ? "PLAYED" : "UP NEXT";

    return `<button type="button"
      class="playlist-queue-item ${current ? "is-current" : ""} ${played ? "is-played" : ""}"
      data-playlist-queue-index="${index}" ${current ? "aria-current=\"true\"" : ""}>
      <span class="playlist-queue-number">${index + 1}</span>
      <span class="playlist-queue-item-info">
        <strong>${esc(title)}</strong>
        <small>${label}</small>
      </span>
      <span class="playlist-queue-state">${state}</span>
    </button>`;
  }).join("");

  return `<section class="playlist-queue-panel" id="playlistQueuePanel">
    <div class="playlist-queue-heading">
      <strong>Playlist queue</strong>
      <span>${playlistPlaybackIndex + 1} of ${playlistPlaybackQueue.length}</span>
    </div>
    <div class="playlist-queue-list">${rows}</div>
  </section>`;
}

function wirePlaylistQueueUI() {
  document.querySelectorAll("[data-playlist-queue-index]").forEach(button => {
    button.addEventListener("click", () => {
      const index = Number(button.dataset.playlistQueueIndex);
      if (Number.isInteger(index)) playPlaylistVideoAt(index);
    });
  });
}

let mediaDockCollapseTimer = null;

function mediaDockScheduleCollapse(media, message="Paused"){
  if(mediaDockCollapseTimer !== null){
    clearTimeout(mediaDockCollapseTimer);
  }

  const root = $("#mediaDock");
  const status = $("#mediaDockStatus");
  if(status) status.textContent = message + " · folding in 10 seconds";

  mediaDockCollapseTimer = setTimeout(()=>{
    if(!media?.isConnected) return;

    if(media.paused || media.ended){
      root?.classList.add("is-collapsed");
      root?.classList.remove("is-expanded");
      if(status) status.textContent = message;
    }
  },10000);
}

function mediaDockBindPlayback(media){
  if(!media) return;

  media.addEventListener("play",()=>{
    if(mediaDockCollapseTimer !== null){
      clearTimeout(mediaDockCollapseTimer);
      mediaDockCollapseTimer = null;
    }
    $("#mediaDock")?.classList.remove("is-collapsed");
    const status = $("#mediaDockStatus");
    if(status) status.textContent = "Now playing";
  });

  media.addEventListener("pause",()=>{
    if(media.ended) return;
    mediaDockScheduleCollapse(media,"Paused");
  });

  media.addEventListener("ended",()=>{
    mediaDockScheduleCollapse(media,"Finished");
  });

  if(media.paused || media.ended){
    mediaDockScheduleCollapse(media,media.ended?"Finished":"Ready");
  }
}


let mediaDockShuffleEnabled = false;
let mediaDockRepeatMode = "off";
let mediaDockVolume = 1;

try {
  const prefs = JSON.parse(localStorage.getItem("kb_media_dock_controls_v1") || "{}");
  mediaDockShuffleEnabled = prefs.shuffle === true;
  mediaDockRepeatMode = ["off","all","one"].includes(prefs.repeat) ? prefs.repeat : "off";
  mediaDockVolume = Number.isFinite(Number(prefs.volume)) ? Math.max(0,Math.min(1,Number(prefs.volume))) : 1;
} catch(error) {}

function mediaDockSaveControlPreferences(){
  try {
    localStorage.setItem("kb_media_dock_controls_v1",JSON.stringify({
      shuffle:mediaDockShuffleEnabled,
      repeat:mediaDockRepeatMode,
      volume:mediaDockVolume
    }));
  } catch(error) {}
}

function mediaDockUpdateAudioControls(audio){
  const play = $("#mediaDockPlayPause");
  const shuffle = $("#mediaDockShuffle");
  const repeat = $("#mediaDockRepeat");
  const volume = $("#mediaDockVolume");

  if(play){
    play.textContent = audio && !audio.paused ? "Ⅱ" : "▶";
    play.setAttribute("aria-label",audio && !audio.paused ? "Pause" : "Play");
  }

  if(shuffle){
    shuffle.classList.toggle("active",mediaDockShuffleEnabled);
    shuffle.setAttribute("aria-pressed",String(mediaDockShuffleEnabled));
  }

  if(repeat){
    repeat.textContent = mediaDockRepeatMode === "one" ? "↻¹" : "↻";
    repeat.classList.toggle("active",mediaDockRepeatMode !== "off");
    repeat.setAttribute("aria-label","Repeat " + mediaDockRepeatMode);
    repeat.title = "Repeat: " + mediaDockRepeatMode;
  }

  if(volume) volume.value = String(mediaDockVolume);
}

function mediaDockQueueNextIndex(currentIndex,manual=false){
  const length = playlistPlaybackQueue.length;
  if(!length) return -1;

  if(!manual && mediaDockRepeatMode === "one") return currentIndex;

  if(mediaDockShuffleEnabled && length > 1){
    const choices = Array.from({length},(_,i)=>i).filter(i=>i!==currentIndex);
    return choices[Math.floor(Math.random()*choices.length)];
  }

  if(currentIndex + 1 < length) return currentIndex + 1;
  if(mediaDockRepeatMode === "all") return 0;
  return -1;
}

function mediaDockNextTrack(){
  const next = mediaDockQueueNextIndex(playlistPlaybackIndex,true);
  if(next >= 0) playPlaylistVideoAt(next);
}

function mediaDockPreviousTrack(){
  const audio = $("#playlistAudioElement");

  if(audio && audio.currentTime > 3){
    audio.currentTime = 0;
    return;
  }

  const length = playlistPlaybackQueue.length;
  if(!length) return;

  let previous = -1;

  if(mediaDockShuffleEnabled && length > 1){
    const choices = Array.from({length},(_,i)=>i)
      .filter(i=>i!==playlistPlaybackIndex);
    previous = choices[Math.floor(Math.random()*choices.length)];
  }else if(playlistPlaybackIndex > 0){
    previous = playlistPlaybackIndex - 1;
  }else if(mediaDockRepeatMode === "all"){
    previous = length - 1;
  }

  if(previous >= 0) playPlaylistVideoAt(previous);
  else if(audio) audio.currentTime = 0;
}

function wireMediaDockAudioControls(audio){
  const controls = $("#mediaDockAudioControls");
  const timeline = $("#mediaDockAudioTimeline");
  const seek = $("#mediaDockSeek");
  const elapsed = $("#mediaDockElapsed");
  const durationLabel = $("#mediaDockDuration");

  if(controls) controls.hidden = !audio;
  if(timeline) timeline.hidden = !audio;
  if(!audio) return;

  audio.volume = mediaDockVolume;

  const formatTime = seconds=>{
    if(!Number.isFinite(seconds) || seconds < 0) return "0:00";
    const total = Math.floor(seconds);
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const secs = total % 60;
    return hours
      ? `${hours}:${String(minutes).padStart(2,"0")}:${String(secs).padStart(2,"0")}`
      : `${minutes}:${String(secs).padStart(2,"0")}`;
  };

  const updateTimeline = ()=>{
    const hasDuration = Number.isFinite(audio.duration) && audio.duration > 0;
    if(seek){
      seek.disabled = !hasDuration;
      if(hasDuration && document.activeElement !== seek){
        seek.value = String(Math.min(1000, Math.max(0,
          Math.round((audio.currentTime / audio.duration) * 1000)
        )));
      }else if(!hasDuration){
        seek.value = "0";
      }
    }
    if(elapsed) elapsed.textContent = formatTime(audio.currentTime);
    if(durationLabel){
      durationLabel.textContent = hasDuration ? formatTime(audio.duration) : "--:--";
    }
  };

  const play = $("#mediaDockPlayPause");
  const shuffle = $("#mediaDockShuffle");
  const previous = $("#mediaDockPrevious");
  const next = $("#mediaDockNext");
  const repeat = $("#mediaDockRepeat");
  const volume = $("#mediaDockVolume");

  if(play) play.onclick = ()=>{
    if(audio.paused){
      audio.play().catch(error=>{
        const status=$("#mediaDockStatus");
        if(status) status.textContent="Playback could not start: "+error.message;
      });
    }else{
      audio.pause();
    }
  };

  if(shuffle) shuffle.onclick = ()=>{
    mediaDockShuffleEnabled = !mediaDockShuffleEnabled;
    mediaDockSaveControlPreferences();
    mediaDockUpdateAudioControls(audio);
  };

  if(previous) previous.onclick = mediaDockPreviousTrack;
  if(next) next.onclick = mediaDockNextTrack;

  if(repeat) repeat.onclick = ()=>{
    mediaDockRepeatMode = ({
      off:"all",all:"one",one:"off"
    })[mediaDockRepeatMode];
    mediaDockSaveControlPreferences();
    mediaDockUpdateAudioControls(audio);
  };

  if(volume) volume.oninput = event=>{
    mediaDockVolume = Number(event.currentTarget.value);
    audio.volume = mediaDockVolume;
    mediaDockSaveControlPreferences();
  };

  if(seek){
    seek.oninput = ()=>{
      if(!Number.isFinite(audio.duration) || audio.duration <= 0) return;
      const previewTime = (Number(seek.value) / 1000) * audio.duration;
      if(elapsed) elapsed.textContent = formatTime(previewTime);
    };
    seek.onchange = ()=>{
      if(!Number.isFinite(audio.duration) || audio.duration <= 0) return;
      audio.currentTime = (Number(seek.value) / 1000) * audio.duration;
      updateTimeline();
    };
  }

  audio.addEventListener("loadedmetadata", updateTimeline);
  audio.addEventListener("durationchange", updateTimeline);
  audio.addEventListener("timeupdate", updateTimeline);
  audio.addEventListener("seeked", updateTimeline);
  audio.addEventListener("play",()=>mediaDockUpdateAudioControls(audio));
  audio.addEventListener("pause",()=>mediaDockUpdateAudioControls(audio));
  audio.addEventListener("ended",()=>mediaDockUpdateAudioControls(audio));

  updateTimeline();
  mediaDockUpdateAudioControls(audio);
}
function showMediaDock(kind,title,html){
  const root = $("#mediaDock");
  const content = $("#mediaDockContent");
  if(!root || !content){
    modal(html);
    return;
  }

  if(mediaDockCollapseTimer !== null){
    clearTimeout(mediaDockCollapseTimer);
    mediaDockCollapseTimer = null;
  }

  root.dataset.kind = kind;
  root.classList.remove("is-collapsed","is-expanded","is-closed","cinema-mode","video-dimmed","is-audio","is-video");
  root.classList.add(kind === "audio" ? "is-audio" : "is-video");

  const titleNode = $("#mediaDockTitle");
  const statusNode = $("#mediaDockStatus");
  if(titleNode) titleNode.textContent = String(title || "Now playing").slice(0,120);
  if(statusNode) statusNode.textContent = kind === "video" ? "Video" : "Audio";

  content.innerHTML = html;

  const closeButton = $("#mediaDockClose");
  if(closeButton) closeButton.onclick = ()=>{
    const activeMedia = content.querySelector("audio,video");
    if(activeMedia){
      try{
        activeMedia.pause();
        activeMedia.querySelectorAll("source").forEach(source=>source.remove());
        activeMedia.removeAttribute("src");
        activeMedia.load();
      }catch(error){}
    }
    clearMediaDock();
  };

  const expand = $("#mediaDockExpand");
  const collapse = $("#mediaDockCollapse");

  if(expand){
    expand.hidden = kind !== "video";
    expand.disabled = kind !== "video";
    expand.onclick = kind === "video" ? ()=>{
      root.classList.remove("is-collapsed");
      root.classList.add("is-expanded");
    } : null;
  }

  if(collapse){
    collapse.hidden = kind !== "video";
    collapse.disabled = kind !== "video";
    collapse.onclick = kind === "video" ? ()=>{
      root.classList.add("is-collapsed");
      root.classList.remove("is-expanded");
    } : null;
  }

  const media=content.querySelector("#playlistAudioElement, #katzVideoPlayer");
  mediaDockBindPlayback(media);
  wireMediaDockAudioControls(
    kind === "audio" ? content.querySelector("#playlistAudioElement") : null
  );
  if(media){
    media.addEventListener("timeupdate",()=>mediaDockSavePosition(media));
    media.addEventListener("seeked",()=>mediaDockSavePosition(media,true));
    media.addEventListener("pause",()=>mediaDockSavePosition(media,true));
    media.addEventListener("ended",()=>mediaDockSavePosition(media,true));

    const resume=$("#mediaDockResume");
    if(resume){
      resume.hidden=!media.paused;
      resume.onclick=()=>{
        root.classList.remove("is-collapsed");
        media.play().catch(error=>{
          const status=$("#mediaDockStatus");
          if(status) status.textContent="Press Play to resume · "+error.message;
        });
      };
      media.addEventListener("play",()=>{resume.hidden=true;});
      media.addEventListener("pause",()=>{
        if(!media.ended) resume.hidden=false;
      });
    }
  }
}

function clearMediaDock(){
  try{localStorage.removeItem(MEDIA_DOCK_STORAGE_KEY);}catch(error){}
  if(mediaDockCollapseTimer !== null){
    clearTimeout(mediaDockCollapseTimer);
    mediaDockCollapseTimer = null;
  }

  const root = $("#mediaDock");
  const content = $("#mediaDockContent");
  if(content) content.innerHTML = "";

  const title = $("#mediaDockTitle");
  const status = $("#mediaDockStatus");
  if(title) title.textContent = "Katz-box player";
  if(status) status.textContent = "Nothing playing";

  const expand = $("#mediaDockExpand");
  const collapse = $("#mediaDockCollapse");
  if(expand){
    expand.disabled = true;
    expand.onclick = null;
  }
  if(collapse){
    collapse.disabled = true;
    collapse.onclick = null;
  }

  root?.classList.add("is-collapsed","is-closed");
  root?.classList.remove("is-expanded","cinema-mode","video-dimmed");
  if(root) delete root.dataset.kind;
}

let playerCinemaMode = false;

function syncPlayerCinemaMode(buttonId) {
  const root = $("#mediaDock");
  root?.classList.toggle("cinema-mode", playerCinemaMode);
  if(playerCinemaMode) root?.classList.add("is-expanded");
  else root?.classList.remove("is-expanded");

  const button = buttonId ? $("#" + buttonId) : null;
  if (button) {
    button.textContent = playerCinemaMode ? "Exit cinema mode" : "Cinema mode";
    button.setAttribute("aria-pressed", String(playerCinemaMode));
  }
}

function togglePlayerCinemaMode(buttonId) {
  playerCinemaMode = !playerCinemaMode;
  syncPlayerCinemaMode(buttonId);
}

function resetPlayerCinemaMode() {
  playerCinemaMode = false;
  syncPlayerCinemaMode(null);
}

function openPlaylistAudioPlayer(item, dockResume=null) {
  disposeActiveVideoHls();
  disposePlayerSubtitles();
  const trackId = Number(item.content_id);
  const streamUrl = API_BASE + "/v1/music/tracks/" + trackId + "/stream";
  const position = playlistPlaybackIndex + 1;
  const total = playlistPlaybackQueue.length;

  mediaDockSetSavedState("audio",{
    item,position:dockResume?.position||0
  });
  showMediaDock("audio", [item.title,item.artist_name].filter(Boolean).join(" · ") || "Now playing", `
    <button class="modal-close" id="playlistAudioClose">×</button>
    <section class="playlist-audio-player">
      <div class="playlist-audio-art">♫</div>
      <p class="sub">NOW PLAYING · PLAYLIST</p>
      <label class="playlist-autoplay-toggle">
        <input type="checkbox" id="playlistAudioAutoplay" ${videoAutoplayEnabled ? "checked" : ""}>
        Autoplay next item
      </label>
      <div class="playlist-audio-mode-row">
        <button class="soft" type="button" id="playlistAudioCinemaToggle"
          aria-pressed="${playerCinemaMode}">${playerCinemaMode ? "Exit cinema mode" : "Cinema mode"}</button>
      </div>
      <h2>${esc(item.title || "Untitled track")}</h2>
      <p class="sub">${esc(item.track_release_title || "Music release")}</p>
      <audio id="playlistAudioElement" data-track-id="${trackId}" controls ${videoAutoplayEnabled && !dockResume?.restore ? "autoplay" : ""}
        preload="metadata" crossorigin="use-credentials" src="${streamUrl}"></audio>
      <section class="playlist-audio-lyrics" aria-label="Track lyrics">
        <div class="playlist-audio-lyrics-head">
          <h3>Lyrics</h3>
          <div class="playlist-audio-lyrics-load">
            <label class="sr-only" for="playlistAudioLyricsLanguage">Lyrics language code</label>
            <input class="search" id="playlistAudioLyricsLanguage"
              maxlength="16" value="en" placeholder="Language (en)">
            <button class="soft" type="button" id="playlistAudioLyricsLoad">Load</button>
          </div>
        </div>
        <p class="sub" id="playlistAudioLyricsNotice" aria-live="polite">Load published lyrics for this track.</p>
        <div id="playlistAudioLyricsBody" class="playlist-audio-lyrics-body"></div>
      </section>
      <div class="playlist-audio-settings">
        <label>Speed
          <select id="playlistAudioSpeed" class="search">
            ${[0.5,0.75,1,1.25,1.5,1.75,2].map(n =>
              `<option value="${n}" ${n===1?"selected":""}>${n}×</option>`
            ).join("")}
          </select>
        </label>
        <label>Volume
          <input id="playlistAudioVolume" type="range" min="0" max="1" step="0.05" value="1">
        </label>
      </div>
      ${total > 1 ? `
        <div class="playlist-player-controls">
          <button class="soft" id="playlistAudioPrevious" ${playlistPlaybackIndex<=0?"disabled":""}>◀ Previous</button>
          <span class="sub">${position} of ${total}</span>
          <button class="soft" id="playlistAudioNext" ${playlistPlaybackIndex>=total-1?"disabled":""}>Next ▶</button>
        </div>` : ""}
      ${playlistQueuePanel()}
      <p class="sub" id="playlistAudioNotice" aria-live="polite"></p>
    </section>
  `);

  syncPlayerCinemaMode("playlistAudioCinemaToggle");
  $("#playlistAudioCinemaToggle")?.addEventListener("click", () => {
    togglePlayerCinemaMode("playlistAudioCinemaToggle");
  });

  wirePlaylistQueueUI();
  const audio = $("#playlistAudioElement");
  if(dockResume?.restore && Number(dockResume.position)>0){
    const seek=()=>{
      if(!audio?.isConnected) return;
      const duration=Number(audio.duration);
      audio.currentTime=Number.isFinite(duration)&&duration>0
        ? Math.min(Number(dockResume.position),Math.max(0,duration-0.25))
        : Number(dockResume.position);
      mediaDockSavePosition(audio,true);
    };
    if(audio.readyState>=1) seek();
    else audio?.addEventListener("loadedmetadata",seek,{once:true});
  }
  const lyricsBody = $("#playlistAudioLyricsBody");
  const lyricsNotice = $("#playlistAudioLyricsNotice");
  const lyricsLoadButton = $("#playlistAudioLyricsLoad");
  const lyricsLanguage = $("#playlistAudioLyricsLanguage");
  let activeLyricIndex = -1;

  function syncPlaylistAudioLyrics(){
    if(!audio || !lyricsBody) return;
    const timeMs = audio.currentTime * 1000;
    const rows = lyricsBody.querySelectorAll("[data-lyric-start]");
    let active = null;

    rows.forEach(row=>{
      const start = Number(row.dataset.lyricStart);
      const end = Number(row.dataset.lyricEnd);
      const current = timeMs >= start && timeMs < end;
      row.classList.toggle("is-active",current);
      if(current) active = row;
    });

    const nextIndex = active ? Number(active.dataset.lyricIndex) : -1;
    if(nextIndex !== activeLyricIndex){
      activeLyricIndex = nextIndex;
      active?.scrollIntoView({block:"nearest",behavior:"smooth"});
    }
  }

  async function loadPlaylistAudioLyrics(){
    const language = lyricsLanguage?.value.trim() || "";
    if(!/^[A-Za-z0-9]+(?:-[A-Za-z0-9]+)*$/.test(language) ||
       language.length < 2 || language.length > 16){
      if(lyricsNotice) lyricsNotice.textContent = "Enter a valid language code, such as en or en-US.";
      return;
    }

    if(lyricsLoadButton) lyricsLoadButton.disabled = true;
    if(lyricsNotice) lyricsNotice.textContent = "Loading lyrics…";
    if(lyricsBody) lyricsBody.replaceChildren();
    activeLyricIndex = -1;

    try{
      const lyrics = await musicApi(
        "/v1/music/tracks/"+trackId+"/lyrics/"+encodeURIComponent(language)
      );

      if(!lyricsBody?.isConnected || !audio?.isConnected ||
         audio.dataset.trackId !== String(trackId)) return;

      const lines = Array.isArray(lyrics.lines) ? lyrics.lines : [];
      const content = lines.length
        ? lines.map((line,index)=>{
            const timed = line.start_ms != null && line.end_ms != null;
            const timing = timed
              ? `data-lyric-start="${Number(line.start_ms)}" data-lyric-end="${Number(line.end_ms)}"`
              : "";
            return `<p class="playlist-audio-lyric-line" data-lyric-index="${index}" ${timing}>${esc(line.text || "")}</p>`;
          }).join("")
        : `<p class="playlist-audio-lyric-text">${esc(lyrics.lyrics_text || "")}</p>`;

      lyricsBody.innerHTML = content || '<p class="sub">No lyric text is available.</p>';
      if(lyricsNotice){
        lyricsNotice.textContent = lyrics.status === "draft"
          ? "Draft lyrics — only visible to the artist."
          : "Published lyrics · " + esc(lyrics.language_code || language);
      }
      syncPlaylistAudioLyrics();
    }catch(error){
      if(lyricsNotice){
        lyricsNotice.textContent = error.status === 404
          ? "No published lyrics found for this language."
          : "Could not load lyrics: " + error.message;
      }
    }finally{
      if(lyricsLoadButton) lyricsLoadButton.disabled = false;
    }
  }

  lyricsLoadButton?.addEventListener("click",loadPlaylistAudioLyrics);
  lyricsLanguage?.addEventListener("keydown",event=>{
    if(event.key === "Enter"){
      event.preventDefault();
      loadPlaylistAudioLyrics();
    }
  });
  let musicPlaySessionToken = "";
  let musicPlaySessionStart = null;
  let musicPlayHeartbeatBusy = false;
  let musicPlayHeartbeatAt = 0;
  let musicPlaybackActive = false;

  async function ensureMusicPlaySession(){
    if(musicPlaySessionToken) return true;
    if(musicPlaySessionStart) return musicPlaySessionStart;

    musicPlaySessionStart = musicApi(
      "/v1/music/tracks/"+trackId+"/play-session",
      {method:"POST"}
    ).then(result=>{
      musicPlaySessionToken = result.tracked ? (result.token || "") : "";
      return !!musicPlaySessionToken;
    }).catch(error=>{
      const notice=$("#playlistAudioNotice");
      if(notice && error.status !== 404){
        notice.textContent="Playback analytics temporarily unavailable.";
      }
      return false;
    }).finally(()=>{
      musicPlaySessionStart = null;
    });

    return musicPlaySessionStart;
  }

  async function sendMusicPlayHeartbeat(playing){
    if(musicPlayHeartbeatBusy || !audio) return;
    if(!await ensureMusicPlaySession()) return;

    musicPlayHeartbeatBusy = true;
    try{
      const result = await musicApi("/v1/music/play-sessions/heartbeat",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({
          token:musicPlaySessionToken,
          position_ms:Math.max(0,Math.round(audio.currentTime*1000)),
          playing
        })
      });

      if(result.play_recorded){
        const notice=$("#playlistAudioNotice");
        if(notice) notice.textContent="Qualified play recorded.";
      }
    }catch(error){
      if(error.status===404 || error.status===401){
        musicPlaySessionToken="";
      }
    }finally{
      musicPlayHeartbeatBusy=false;
    }
  }

  function flushMusicPlayHeartbeat(){
    if(!musicPlaybackActive) return;
    musicPlaybackActive=false;
    musicPlayHeartbeatAt=Date.now();
    // Credit the interval that just ended; subsequent paused time is excluded.
    void sendMusicPlayHeartbeat(true);
  }

  audio?.addEventListener("play",()=>{
    musicPlaybackActive=true;
    musicPlayHeartbeatAt=Date.now();
    void ensureMusicPlaySession();
  });

  audio?.addEventListener("pause",flushMusicPlayHeartbeat);

  audio?.addEventListener("timeupdate",()=>{
    syncPlaylistAudioLyrics();
    if(!musicPlaybackActive || audio.paused) return;

    const now=Date.now();
    if(now-musicPlayHeartbeatAt>=10_000){
      musicPlayHeartbeatAt=now;
      void sendMusicPlayHeartbeat(true);
    }
  });

  audio?.addEventListener("seeked",syncPlaylistAudioLyrics);

  audio?.addEventListener("ended",flushMusicPlayHeartbeat);

  audio?.addEventListener("ended", () => {
    if(mediaDockRepeatMode === "one"){
      audio.currentTime = 0;
      audio.play().catch(()=>{});
      return;
    }

    const next = mediaDockQueueNextIndex(playlistPlaybackIndex);
    if(next >= 0 && (videoAutoplayEnabled || mediaDockRepeatMode === "all")){
      playPlaylistVideoAt(next);
    } else if($("#playlistAudioNotice")){
      $("#playlistAudioNotice").textContent =
        "Track finished. Use Next to continue.";
    }
  });

  audio?.addEventListener("error", () => {
    const notice = $("#playlistAudioNotice");
    if (notice) notice.textContent = "This track could not be played. Check that the release is published and available.";
  });

  $("#playlistAudioAutoplay")?.addEventListener("change", event => {
    videoAutoplayEnabled = event.target.checked;
    if (audio) audio.autoplay = videoAutoplayEnabled;
  });

  $("#playlistAudioSpeed")?.addEventListener("change", event => {
    if (audio) audio.playbackRate = Number(event.target.value);
  });

  $("#playlistAudioVolume")?.addEventListener("input", event => {
    if (audio) audio.volume = Number(event.target.value);
  });

  $("#playlistAudioPrevious")?.addEventListener("click", () => {
    playPlaylistVideoAt(playlistPlaybackIndex - 1);
  });

  $("#playlistAudioNext")?.addEventListener("click", () => {
    playPlaylistVideoAt(playlistPlaybackIndex + 1);
  });

  $("#playlistAudioClose").onclick = () => {
    audio?.pause();
    playlistPlaybackQueue = [];
    playlistPlaybackIndex = -1;
    resetPlayerCinemaMode();
    clearMediaDock();
  };

  if(videoAutoplayEnabled && !dockResume?.restore) {
    audio?.play().catch(() => {
      const notice = $("#playlistAudioNotice");
      if (notice) notice.textContent = "Press Play to start audio.";
    });
  }
}

function playPlaylistVideoAt(index) {
  if (index < 0 || index >= playlistPlaybackQueue.length) return;

  const item = playlistPlaybackQueue[index];
  if (!item) return;

  playlistPlaybackIndex = index;

  if (item.content_type === "track" && item.track_status === "ready") {
    openPlaylistAudioPlayer(item);
    return;
  }

  if (item.content_type === "music_video") {
    if (item.music_video_status !== "ready" || !item.music_video_video_id) return;
    const video = {
      id: Number(item.music_video_video_id),
      user_id: Number(item.music_video_user_id),
      title: item.title || "Music video",
      description: item.music_video_description || "",
      duration_ms: item.duration_ms,
      is_short: item.music_video_is_short === true,
      view_count: Number(item.music_video_view_count) || 0,
      visibility: item.music_video_visibility || "public",
      status: "ready"
    };
    openVideoPlayer(video, video.is_short);
    return;
  }

  if (item.content_type !== "video" || item.video_status !== "ready") return;

  const video = {
    id: Number(item.content_id),
    user_id: Number(item.video_user_id),
    title: item.title || "Playlist video",
    description: item.video_description || "",
    duration_ms: item.duration_ms,
    is_short: item.video_is_short === true,
    view_count: Number(item.video_view_count) || 0,
    visibility: item.video_visibility || "public",
    status: item.video_status
  };

  openVideoPlayer(video, video.is_short);
}

function startPlaylistVideoPlayback(items, startIndex = 0) {
  playlistPlaybackQueue = items.filter(item =>
    (item.content_type === "video" && item.video_status === "ready") ||
    (item.content_type === "music_video" && item.music_video_status === "ready" && item.music_video_video_id) ||
    (item.content_type === "track" && item.track_status === "ready")
  );
  playlistPlaybackIndex = -1;

  if (!playlistPlaybackQueue.length) {
    alert("This playlist has no ready audio tracks or videos to play.");
    return;
  }

  playPlaylistVideoAt(startIndex);
}


function mediaDockSafeVideo(v){
  const id=Number(v?.id);
  if(!Number.isSafeInteger(id)||id<=0) return null;
  return {
    id,user_id:Number(v.user_id)||0,
    title:String(v.title||"Video").slice(0,160),
    description:String(v.description||"").slice(0,3000),
    duration_ms:Number(v.duration_ms)||0,
    is_short:v.is_short===true,
    view_count:Number(v.view_count)||0,
    visibility:String(v.visibility||"public"),
    status:"ready",
    live_broadcast_id:Number(v.live_broadcast_id)||0,
    created_at:String(v.created_at||"").slice(0,80)
  };
}

function mediaDockSafeQueue(items){
  if(!Array.isArray(items)) return [];
  return items.slice(0,200).map(item=>{
    if(!item) return null;
    const type=item.content_type;
    if(type==="track"){
      const id=Number(item.content_id);
      if(!Number.isSafeInteger(id)||id<=0) return null;
      return {
        content_type:"track",content_id:id,title:String(item.title||"Track"),
        track_status:"ready",duration_ms:Number(item.duration_ms)||0,
        track_release_title:String(item.track_release_title||""),
        artist_name:String(item.artist_name||"")
      };
    }
    if(type==="video"){
      const id=Number(item.content_id);
      if(!Number.isSafeInteger(id)||id<=0) return null;
      return {
        content_type:"video",content_id:id,title:String(item.title||"Video"),
        video_user_id:Number(item.video_user_id)||0,
        video_description:String(item.video_description||""),
        duration_ms:Number(item.duration_ms)||0,
        video_is_short:item.video_is_short===true,
        video_view_count:Number(item.video_view_count)||0,
        video_visibility:String(item.video_visibility||"public"),
        video_status:"ready"
      };
    }
    if(type==="music_video"){
      const id=Number(item.music_video_video_id);
      if(!Number.isSafeInteger(id)||id<=0) return null;
      return {
        content_type:"music_video",content_id:Number(item.content_id)||id,
        title:String(item.title||"Music video"),
        duration_ms:Number(item.duration_ms)||0,
        music_video_video_id:id,
        music_video_user_id:Number(item.music_video_user_id)||0,
        music_video_description:String(item.music_video_description||""),
        music_video_is_short:item.music_video_is_short===true,
        music_video_view_count:Number(item.music_video_view_count)||0,
        music_video_visibility:String(item.music_video_visibility||"public"),
        music_video_status:"ready"
      };
    }
    return null;
  }).filter(Boolean);
}

function mediaDockSetSavedState(kind,data){
  const state={
    version:1,kind,
    position:Math.max(0,Number(data.position)||0),
    saved_at:Date.now(),
    queue:mediaDockSafeQueue(playlistPlaybackQueue),
    index:playlistPlaybackIndex
  };

  if(kind==="audio"){
    state.item=mediaDockSafeQueue([data.item])[0];
    if(!state.item) return;
    if(!state.queue.length) state.queue=[state.item];
  }else{
    state.video=mediaDockSafeVideo(data.video);
    if(!state.video) return;
    state.short=data.short===true;
    state.replayQueue=(Array.isArray(data.replayQueue)?data.replayQueue:[])
      .slice(0,100).map(mediaDockSafeVideo).filter(Boolean);
  }

  try{
    localStorage.setItem(MEDIA_DOCK_STORAGE_KEY,JSON.stringify(state));
  }catch(error){
    console.warn("Could not save playback state:",error);
  }
}

function mediaDockSavePosition(media,force=false){
  if(!media) return;
  try{
    const state=JSON.parse(localStorage.getItem(MEDIA_DOCK_STORAGE_KEY)||"null");
    if(!state||state.version!==1) return;
    const now=Date.now();
    if(!force && now-(Number(state.saved_at)||0)<1800) return;
    const position=Number(media.currentTime);
    if(!Number.isFinite(position)||position<0) return;
    state.position=position;
    state.was_playing=!media.paused&&!media.ended;
    state.saved_at=now;
    localStorage.setItem(MEDIA_DOCK_STORAGE_KEY,JSON.stringify(state));
  }catch(error){
    console.warn("Could not update playback position:",error);
  }
}

function mediaDockRestoreLast(){
  let state;
  try{
    state=JSON.parse(localStorage.getItem(MEDIA_DOCK_STORAGE_KEY)||"null");
  }catch(error){
    return;
  }
  if(!state||state.version!==1) return;
  if(Date.now()-(Number(state.saved_at)||0)>90*24*60*60*1000) return;

  const position=Math.max(0,Number(state.position)||0);
  playlistPlaybackQueue=mediaDockSafeQueue(state.queue);
  playlistPlaybackIndex=Number(state.index);

  if(!Number.isInteger(playlistPlaybackIndex)) playlistPlaybackIndex=-1;

  if(state.kind==="audio"){
    const item=mediaDockSafeQueue([state.item])[0];
    if(!item) return;
    if(!playlistPlaybackQueue.length){
      playlistPlaybackQueue=[item];
      playlistPlaybackIndex=0;
    }
    if(playlistPlaybackIndex<0) playlistPlaybackIndex=0;
    openPlaylistAudioPlayer(item,{restore:true,position});
  }else if(state.kind==="video"){
    const video=mediaDockSafeVideo(state.video);
    if(!video) return;
    const replayQueue=(Array.isArray(state.replayQueue)?state.replayQueue:[])
      .map(mediaDockSafeVideo).filter(Boolean);
    openVideoPlayer(
      video,state.short===true,
      replayQueue.length?replayQueue:null,
      replayQueue.length?{currentTime:position}:null,
      {restore:true,position}
    );
  }else{
    return;
  }

  $("#mediaDock")?.classList.remove("is-collapsed","is-expanded");
  const status=$("#mediaDockStatus");
  if(status) status.textContent="Restored · press Resume to continue";
}

window.addEventListener("pagehide",()=>{
  const media=$("#mediaDockContent")?.querySelector("audio,video");
  if(media) mediaDockSavePosition(media,true);
});


function playlistDetail() {
  if (!activePlaylistData) {
    return `${header("Playlist", "Loading playlist…")}<div class="empty">Loading playlist contents…</div>`;
  }

  const p = activePlaylistData.playlist;
  const items = activePlaylistData.items || [];
  const canEdit = Boolean(p.is_owner);

  const itemRows = items.length ? items.map((item, index) => `
    <article class="playlist-item">
      <div class="playlist-item-number">${index + 1}</div>
      <div class="playlist-item-info">
        <b>${esc(item.title || "Untitled item")}</b>
        <small>${esc(item.content_type)} · ID ${item.content_id}${item.duration_ms ? " · " + (item.duration_ms / 1000).toFixed(1) + " sec" : ""}</small>
      </div>
      ${(item.content_type==="video" && item.video_status==="ready") ||
         (item.content_type==="music_video" && item.music_video_status==="ready" && item.music_video_video_id) ||
         (item.content_type==="track" && item.track_status==="ready")
        ? `<button class="soft" type="button" data-playlist-video="${index}">▶ Play</button>`
        : ""}
      ${canEdit ? `
        <div class="playlist-item-actions">
          <button class="soft" data-playlist-move="${item.id}" data-direction="-1" ${index === 0 ? "disabled" : ""}>↑</button>
          <button class="soft" data-playlist-move="${item.id}" data-direction="1" ${index === items.length - 1 ? "disabled" : ""}>↓</button>
          <button class="soft" data-playlist-remove="${item.id}">Remove</button>
        </div>` : ""}
    </article>
  `).join("") : '<div class="empty">This playlist is empty. Add some music or videos to get started.</div>';

  return `${header(esc(p.title), `${esc(p.playlist_type)} playlist · ${Number(p.item_count)||0} items`,
    '<button class="soft" id="playlistBack">← Playlists</button>')}
    <section class="playlist-detail">
      <p class="sub">${esc(p.description || "No description yet.")}</p>
      <div class="playlist-detail-meta">
        <span>${esc(p.visibility)}</span>
        <span>${Number(p.follower_count)||0} followers</span>
      </div>
      <div class="playlist-detail-actions">
        ${items.some(item =>
          (item.content_type==="video" && item.video_status==="ready") ||
          (item.content_type==="music_video" && item.music_video_status==="ready" && item.music_video_video_id) ||
          (item.content_type==="track" && item.track_status==="ready")
        ) ? '<button class="primary" id="playlistPlayAllVideos">▶ Play all</button>' : ""}
        ${canEdit ? '<button class="primary" id="playlistAddItem">＋ Add item</button><button class="soft" id="playlistEdit">Edit details</button><button class="soft" id="playlistDelete">Delete playlist</button>' : ""}
        ${!canEdit && authUser ? `<button class="primary" id="playlistFollow">${p.is_following ? "Unfollow playlist" : "Follow playlist"}</button>` : ""}
      </div>
      ${canEdit ? `
        <label class="playlist-visibility-label">Visibility
          <select class="search" id="playlistVisibility">
            <option value="private" ${p.visibility==="private"?"selected":""}>Private</option>
            <option value="unlisted" ${p.visibility==="unlisted"?"selected":""}>Unlisted</option>
            <option value="public" ${p.visibility==="public"?"selected":""}>Public</option>
          </select>
        </label>` : ""}
      <div class="playlist-items">${itemRows}</div>
    </section>`;
}

async function loadPlaylistLibrary() {
  const root = $("#playlistLibrary");
  if (!root) return;

  root.innerHTML = '<div class="empty">Loading playlists…</div>';

  try {
    let mine = [];
    if (authUser) {
      mine = await playlistApi("/v1/playlists/mine");
    }

    const discovered = await playlistApi("/v1/playlists");

    playlistLibrary = [...mine, ...discovered.filter(item =>
      !mine.some(owned => Number(owned.id) === Number(item.id))
    )];

    const ownHtml = mine.length
      ? mine.map(playlistCard).join("")
      : '<div class="empty">You have not created or joined any playlists yet.</div>';

    const publicHtml = discovered.length
      ? discovered.filter(item => !mine.some(owned => Number(owned.id) === Number(item.id))).map(playlistCard).join("")
      : '<div class="empty">No public playlists to discover yet.</div>';

    root.innerHTML = `
      <section class="playlist-section">
        <h2>Your playlists</h2>
        <div class="playlist-grid">${ownHtml}</div>
      </section>
      <section class="playlist-section">
        <h2>Discover public playlists</h2>
        <div class="playlist-grid">${publicHtml}</div>
      </section>`;

    wirePlaylistUI();
  } catch (error) {
    root.innerHTML = `<div class="empty">${esc(error.message)}
      <br><button class="soft" id="playlistRetry">Try again</button></div>`;
    $("#playlistRetry")?.addEventListener("click", loadPlaylistLibrary);
  }
}

async function loadPlaylistDetail() {
  if (!activePlaylistId) return;

  try {
    activePlaylistData = await playlistApi("/v1/playlists/" + activePlaylistId);
    render();
  } catch (error) {
    activePlaylistData = null;
    $("#view").innerHTML = `${header("Playlist", "Could not load playlist.")}<div class="empty">${esc(error.message)}<button class="soft" id="playlistBack">Back</button></div>`;
    $("#playlistBack")?.addEventListener("click", () => go("Playlists"));
  }
}

async function openPlaylist(id) {
  activePlaylistId = Number(id);
  activePlaylistData = null;
  tab = "Playlist";
  $$(".nav,.mobile-nav button").forEach(button =>
    button.classList.toggle("active", button.dataset.tab === "Playlists")
  );
  render();
  await loadPlaylistDetail();
}

function showCreatePlaylist() {
  if (!authUser) {
    showAuthModal("login");
    return;
  }

  modal(`<button class="modal-close" id="playlistModalClose">×</button>
    <h2>Create a playlist</h2>
    <form id="playlistCreateForm" class="music-form">
      <label>Playlist name
        <input class="search" name="title" maxlength="160" required placeholder="e.g. My favourite music videos">
      </label>
      <label>Description
        <textarea class="search" name="description" maxlength="3000" rows="3" placeholder="What is this collection about?"></textarea>
      </label>
      <label>Playlist type
        <select class="search" name="playlist_type">
          <option value="music">Music — audio tracks</option>
          <option value="video">Video — regular and music videos</option>
          <option value="mixed">Mixed — music and videos</option>
        </select>
      </label>
      <label>Visibility
        <select class="search" name="visibility">
          <option value="private">Private</option>
          <option value="unlisted">Unlisted</option>
          <option value="public">Public</option>
        </select>
      </label>
      <p class="music-feedback" id="playlistCreateFeedback"></p>
      <button class="primary" id="playlistCreateSubmit" type="submit">Create playlist</button>
    </form>`);

  $("#playlistModalClose").onclick = closeModal;

  $("#playlistCreateForm").addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const button = $("#playlistCreateSubmit");
    const feedback = $("#playlistCreateFeedback");
    button.disabled = true;
    feedback.textContent = "Creating playlist…";

    try {
      const body = Object.fromEntries(new FormData(form).entries());
      const created = await playlistApi("/v1/playlists", {
        method: "POST",
        body: JSON.stringify(body)
      });
      closeModal();
      await loadPlaylistLibrary();
      await openPlaylist(created.id);
    } catch (error) {
      feedback.textContent = error.message;
      button.disabled = false;
    }
  });
}

function showAddPlaylistItem() {
  const p = activePlaylistData?.playlist;
  if (!p) return;

  const types = p.playlist_type === "music"
    ? [["track", "Audio track"]]
    : p.playlist_type === "video"
      ? [["video", "Regular video"], ["music_video", "Music video"]]
      : [["track", "Audio track"], ["video", "Regular video"], ["music_video", "Music video"]];

  modal(`<button class="modal-close" id="playlistModalClose">×</button>
    <h2>Add an item</h2>
    <form id="playlistAddForm" class="music-form">
      <label>Content type
        <select class="search" name="content_type">
          ${types.map(([value,label]) => `<option value="${value}">${label}</option>`).join("")}
        </select>
      </label>
      <label>Content ID
        <input class="search" name="content_id" type="number" min="1" step="1" required placeholder="Enter the track or video ID">
      </label>
      <p class="sub">Only publicly playable, ready content can currently be added.</p>
      <p class="music-feedback" id="playlistAddFeedback"></p>
      <button class="primary" id="playlistAddSubmit" type="submit">Add to playlist</button>
    </form>`);

  $("#playlistModalClose").onclick = closeModal;

  $("#playlistAddForm").addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const button = $("#playlistAddSubmit");
    const feedback = $("#playlistAddFeedback");
    const values = Object.fromEntries(new FormData(form).entries());
    values.content_id = Number(values.content_id);

    if (!Number.isSafeInteger(values.content_id) || values.content_id < 1) {
      feedback.textContent = "Enter a valid content ID.";
      return;
    }

    button.disabled = true;
    feedback.textContent = "Adding item…";

    try {
      await playlistApi(`/v1/playlists/${activePlaylistId}/items`, {
        method: "POST",
        body: JSON.stringify(values)
      });
      closeModal();
      await loadPlaylistDetail();
    } catch (error) {
      feedback.textContent = error.message;
      button.disabled = false;
    }
  });
}

function showEditPlaylist() {
  const p = activePlaylistData?.playlist;
  if (!p) return;

  modal(`<button class="modal-close" id="playlistModalClose">×</button>
    <h2>Edit playlist</h2>
    <form id="playlistEditForm" class="music-form">
      <label>Title
        <input class="search" name="title" maxlength="160" required value="${esc(p.title)}">
      </label>
      <label>Description
        <textarea class="search" name="description" maxlength="3000" rows="3">${esc(p.description||"")}</textarea>
      </label>
      <label>Visibility
        <select class="search" name="visibility">
          <option value="private" ${p.visibility==="private"?"selected":""}>Private</option>
          <option value="unlisted" ${p.visibility==="unlisted"?"selected":""}>Unlisted</option>
          <option value="public" ${p.visibility==="public"?"selected":""}>Public</option>
        </select>
      </label>
      <p class="music-feedback" id="playlistEditFeedback"></p>
      <button class="primary" type="submit">Save changes</button>
    </form>`);

  $("#playlistModalClose").onclick = closeModal;

  $("#playlistEditForm").addEventListener("submit", async event => {
    event.preventDefault();
    const feedback = $("#playlistEditFeedback");
    const button = event.currentTarget.querySelector('button[type="submit"]');
    button.disabled = true;

    try {
      const body = Object.fromEntries(new FormData(event.currentTarget).entries());
      await playlistApi("/v1/playlists/" + activePlaylistId, {
        method: "PUT",
        body: JSON.stringify(body)
      });
      closeModal();
      await loadPlaylistDetail();
    } catch (error) {
      feedback.textContent = error.message;
      button.disabled = false;
    }
  });
}


async function showAddContentToPlaylist(contentType, contentId) {
  if (!authUser) {
    alert("Please sign in to add content to a playlist.");
    return;
  }

  try {
    const data = await playlistApi("/v1/playlists/mine");
    const playlists = Array.isArray(data) ? data : (data.playlists || []);
    const compatible = playlists.filter(p =>
      contentType === "track"
        ? ["music", "mixed"].includes(p.playlist_type)
        : ["video", "mixed"].includes(p.playlist_type)
    );

    if (!compatible.length) {
      modal(`
        <div class="modal-head">
          <h2>Add to playlist</h2>
          <button class="soft" type="button" id="playlistPickerClose">Close</button>
        </div>
        <div class="empty">
          You don't have a compatible playlist yet.
          <p>Create a ${contentType === "track" ? "Music or Mixed" : "Video or Mixed"} playlist first.</p>
          <button class="primary" type="button" id="playlistPickerCreate">Create playlist</button>
        </div>
      `);
      $("#playlistPickerClose")?.addEventListener("click", closeModal);
      $("#playlistPickerCreate")?.addEventListener("click", () => {
        closeModal();
        showCreatePlaylist();
      });
      return;
    }

    modal(`
      <div class="modal-head">
        <h2>Add to playlist</h2>
        <button class="soft" type="button" id="playlistPickerClose">Close</button>
      </div>
      <form id="addContentToPlaylistForm" class="music-form">
        <label>Choose a playlist
          <select class="search" id="addContentPlaylistSelect" required>
            ${compatible.map(p => `
              <option value="${Number(p.id)}">${esc(p.title)} · ${esc(p.playlist_type)}</option>
            `).join("")}
          </select>
        </label>
        <button class="primary" type="submit">Add content</button>
        <span class="music-feedback" id="addContentPlaylistFeedback"></span>
      </form>
    `);

    $("#playlistPickerClose")?.addEventListener("click", closeModal);
    $("#addContentToPlaylistForm")?.addEventListener("submit", async event => {
      event.preventDefault();
      const form = event.currentTarget;
      const button = form.querySelector('button[type="submit"]');
      const feedback = $("#addContentPlaylistFeedback");
      button.disabled = true;
      feedback.textContent = "Adding…";

      try {
        const playlistId = $("#addContentPlaylistSelect").value;
        await playlistApi(`/v1/playlists/${playlistId}/items`, {
          method: "POST",
          body: JSON.stringify({
            content_type: contentType,
            content_id: Number(contentId)
          })
        });
        feedback.textContent = "Added to playlist!";
        setTimeout(closeModal, 650);
      } catch (error) {
        feedback.textContent = error.message;
        button.disabled = false;
      }
    });
  } catch (error) {
    alert(error.message || "Could not load your playlists.");
  }
}

let playlistAddDelegationInstalled = false;

function installPlaylistAddDelegation() {
  if (playlistAddDelegationInstalled) return;
  const root = $("#view");
  if (!root) return;

  playlistAddDelegationInstalled = true;
  root.addEventListener("click", event => {
    const button = event.target.closest("[data-add-playlist-content]");
    if (!button || !root.contains(button)) return;
    event.preventDefault();
    showAddContentToPlaylist(
      button.dataset.contentType,
      button.dataset.contentId
    );
  });
}

function wirePlaylistUI() {
  installPlaylistAddDelegation();

  $$("[data-playlist-video]").forEach(button => {
    button.addEventListener("click", () => {
      const items = activePlaylistData?.items || [];
      const itemIndex = Number(button.dataset.playlistVideo);
      const selected = items[itemIndex];
      const playable = items.filter(item =>
        (item.content_type === "video" && item.video_status === "ready") ||
        (item.content_type === "music_video" && item.music_video_status === "ready" && item.music_video_video_id) ||
        (item.content_type === "track" && item.track_status === "ready")
      );
      const playableIndex = playable.indexOf(selected);
      if (playableIndex >= 0) startPlaylistVideoPlayback(items, playableIndex);
    });
  });

  $("#playlistPlayAllVideos")?.addEventListener("click", () => {
    startPlaylistVideoPlayback(activePlaylistData?.items || []);
  });

  $("#playlistCreate")?.addEventListener("click", showCreatePlaylist);
  $("#playlistBack")?.addEventListener("click", () => {
    activePlaylistId = null;
    activePlaylistData = null;
    go("Playlists");
  });
  $("#playlistAddItem")?.addEventListener("click", showAddPlaylistItem);
  $("#playlistEdit")?.addEventListener("click", showEditPlaylist);

  $("#playlistDelete")?.addEventListener("click", async () => {
    if (!confirm("Delete this playlist and all its entries?")) return;
    try {
      await playlistApi("/v1/playlists/" + activePlaylistId, { method: "DELETE" });
      activePlaylistId = null;
      activePlaylistData = null;
      go("Playlists");
    } catch (error) {
      alert(error.message);
    }
  });

  $("#playlistFollow")?.addEventListener("click", async event => {
    const button = event.currentTarget;
    const p = activePlaylistData?.playlist;
    if (!p) return;
    button.disabled = true;

    try {
      await playlistApi(`/v1/playlists/${activePlaylistId}/follow`, {
        method: p.is_following ? "DELETE" : "POST"
      });
      await loadPlaylistDetail();
    } catch (error) {
      alert(error.message);
      button.disabled = false;
    }
  });

  $("#playlistVisibility")?.addEventListener("change", async event => {
    const select = event.currentTarget;
    select.disabled = true;
    try {
      await playlistApi("/v1/playlists/" + activePlaylistId, {
        method: "PUT",
        body: JSON.stringify({ visibility: select.value })
      });
      await loadPlaylistDetail();
    } catch (error) {
      alert(error.message);
      select.disabled = false;
    }
  });

  $$("[data-playlist-open]").forEach(button =>
    button.addEventListener("click", () => openPlaylist(button.dataset.playlistOpen))
  );

  $$("[data-playlist-remove]").forEach(button =>
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await playlistApi(`/v1/playlists/${activePlaylistId}/items/${button.dataset.playlistRemove}`, {
          method: "DELETE"
        });
        await loadPlaylistDetail();
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    })
  );

  $$("[data-playlist-move]").forEach(button =>
    button.addEventListener("click", async () => {
      const items = [...(activePlaylistData?.items || [])];
      const index = items.findIndex(item => Number(item.id) === Number(button.dataset.playlistMove));
      const next = index + Number(button.dataset.direction);
      if (index < 0 || next < 0 || next >= items.length) return;

      [items[index], items[next]] = [items[next], items[index]];
      button.disabled = true;

      try {
        await playlistApi(`/v1/playlists/${activePlaylistId}/items/reorder`, {
          method: "PUT",
          body: JSON.stringify({ item_ids: items.map(item => item.id) })
        });
        await loadPlaylistDetail();
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    })
  );
}

function shorts(){
  return `${header("Shorts","Quick videos, one vertical swipe at a time.")}<div id="shortsFeed" class="shorts-feed"><div class="empty">Loading Shorts…</div></div>`;
}

async function loadShorts(){
  const root=$("#shortsFeed");
  if(!root || shortsLoading) return;
  shortsLoading=true;
  root.innerHTML='<div class="empty">Loading Shorts…</div>';
  try{
    const response=await fetch(API_BASE + "/v1/videos/shorts",{credentials:"include"});
    const data=await response.json().catch(()=>[]);
    if(!response.ok) throw new Error(data.error||"Could not load Shorts.");
    shortsData=Array.isArray(data)?data:[];
    if(!shortsData.length){
      root.innerHTML='<div class="empty">No public Shorts yet. Upload a portrait video up to 3 minutes long from your creator channel.</div>';
      return;
    }
    root.innerHTML=shortsData.map(v=>`
      <article class="shorts-item" data-short-item="${Number(v.id)}">
        <video class="shorts-video" muted playsinline loop preload="metadata"
          poster="${API_BASE}/v1/videos/${Number(v.id)}/poster"
          src="${API_BASE}/v1/videos/${Number(v.id)}/stream"></video>
        <div class="shorts-gradient"></div>
        <div class="shorts-details">
          <strong>${esc(v.title)}</strong>
          <p>${esc(v.description||"")}</p>
          <span>Creator ID ${Number(v.user_id)}</span>
        </div>
        <div class="shorts-actions">
          <button class="short-action" data-short-like="${Number(v.id)}">👍 Like</button>
          <button class="short-action" data-short-dislike="${Number(v.id)}">👎</button>
          <button class="short-action" data-short-comment="${Number(v.id)}">💬 Comment</button>
        </div>
      </article>`).join("");

    if(shortsObserver) shortsObserver.disconnect();
    shortsObserver=new IntersectionObserver(entries=>{
      entries.forEach(entry=>{
        const video=entry.target.querySelector("video");
        if(!video) return;
        if(entry.isIntersecting && entry.intersectionRatio>=0.65){
          video.play().catch(()=>{});
        }else{
          video.pause();
        }
      });
    },{threshold:[0,0.65,1]});
    $$(".shorts-item").forEach(item=>shortsObserver.observe(item));

    $$("[data-short-like],[data-short-dislike]").forEach(button=>{
      button.onclick=()=>shortReact(button);
    });
    $$("[data-short-comment]").forEach(button=>{
      button.onclick=()=>{
        const video=shortsData.find(v=>Number(v.id)===Number(button.dataset.shortComment));
        if(video) playShortVideo(video);
      };
    });
  }catch(error){
    root.innerHTML=`<div class="empty">${esc(error.message)}<br><button class="soft" id="shortsRetry">Retry</button></div>`;
    $("#shortsRetry")?.addEventListener("click",loadShorts);
  }finally{
    shortsLoading=false;
  }
}

async function shortReact(button){
  if(!authUser){showAuthModal("login");return;}
  const id=Number(button.dataset.shortLike||button.dataset.shortDislike);
  const reaction=button.hasAttribute("data-short-like")?"like":"dislike";
  button.disabled=true;
  try{
    const base=API_BASE + "/v1/videos/"+id;
    const stateResponse=await fetch(base+"/reactions",{credentials:"include"});
    const state=await stateResponse.json().catch(()=>({}));
    if(!stateResponse.ok) throw new Error(state.error||"Could not load reaction.");
    const current=state.my_reaction;
    const response=await fetch(base+"/reaction",{
      method:current===reaction?"DELETE":"POST",
      credentials:"include",
      headers:{"Content-Type":"application/json"},
      body:current===reaction?undefined:JSON.stringify({reaction})
    });
    const result=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(result.error||"Could not update reaction.");
    button.textContent=current===reaction?"✓ Removed":"✓ "+(reaction==="like"?"Liked":"Disliked");
  }catch(error){
    alert(error.message);
  }finally{
    button.disabled=false;
  }
}

function katzViewerKey(){
  let key=localStorage.getItem("katz_viewer_key");
  if(!key){
    key=globalThis.crypto?.randomUUID
      ? globalThis.crypto.randomUUID().replace(/-/g,"")
      : Array.from({length:32},()=>Math.floor(Math.random()*16).toString(16)).join("");
    localStorage.setItem("katz_viewer_key",key);
  }
  return key;
}

let videoAutoplayEnabled = true;
let videoSleepTimer = null;


let activeVideoAudioProcessing = null;

function disposePlayerAudioProcessing() {
  const state = activeVideoAudioProcessing;
  if (!state) return;

  activeVideoAudioProcessing = null;

  for (const node of [
    state.source,
    state.voiceFilter,
    state.compressor,
    state.outputGain
  ]) {
    try {
      node?.disconnect();
    } catch (_) {}
  }

  try {
    const closing = state.context.close();
    closing?.catch(() => {});
  } catch (_) {}
}

async function applyPlayerAudioProcessing(
  player, balanced, voice, notice
) {
  if (!player) return false;

  if (
    activeVideoAudioProcessing &&
    activeVideoAudioProcessing.player !== player
  ) {
    disposePlayerAudioProcessing();
  }

  let state = activeVideoAudioProcessing;

  if (!balanced && !voice && !state) {
    player.volume = volume;
    return true;
  }

  const AudioContextClass =
    window.AudioContext || window.webkitAudioContext;

  if (!AudioContextClass) {
    if (notice) {
      notice.textContent =
        "Audio effects are not supported by this browser.";
    }
    player.volume = volume;
    return false;
  }

  if (!state) {
    let context = null;

    try {
      context = new AudioContextClass();

      const source = context.createMediaElementSource(player);
      const voiceFilter = context.createBiquadFilter();
      const compressor = context.createDynamicsCompressor();
      const outputGain = context.createGain();

      voiceFilter.type = "peaking";
      voiceFilter.frequency.value = 2600;
      voiceFilter.Q.value = 1.0;
      voiceFilter.gain.value = 0;

      state = {
        player,
        context,
        source,
        voiceFilter,
        compressor,
        outputGain,
        balanced: false,
        voice: false
      };

      activeVideoAudioProcessing = state;
    } catch (error) {
      console.warn("Could not initialize audio processing:", error);

      try {
        context?.close();
      } catch (_) {}

      if (notice) {
        notice.textContent =
          "Could not initialize audio effects. Standard playback remains available.";
      }
      player.volume = volume;
      return false;
    }
  }

  try {
    const { context, source, voiceFilter, compressor, outputGain } = state;
    const now = context.currentTime;

    state.balanced = balanced;
    state.voice = voice;

    const setParam = (param, value) => {
      try {
        param.setTargetAtTime(value, now, 0.025);
      } catch (_) {
        param.value = value;
      }
    };

    setParam(voiceFilter.gain, voice ? 3.5 : 0);

    if (balanced) {
      setParam(compressor.threshold, -26);
      setParam(compressor.knee, 24);
      setParam(compressor.ratio, 3.0);
      setParam(compressor.attack, 0.008);
      setParam(compressor.release, 0.25);
    } else {
      setParam(compressor.threshold, -12);
      setParam(compressor.knee, 12);
      setParam(compressor.ratio, 1.6);
      setParam(compressor.attack, 0.005);
      setParam(compressor.release, 0.18);
    }

    // Rebuild the signal path without creating another media source.
    for (const node of [source, voiceFilter, compressor, outputGain]) {
      node.disconnect();
    }

    let currentNode = source;

    if (voice) {
      currentNode.connect(voiceFilter);
      currentNode = voiceFilter;
    }

    if (balanced || voice) {
      currentNode.connect(compressor);
      currentNode = compressor;
    }

    currentNode.connect(outputGain);
    outputGain.connect(context.destination);

    const makeupGain = balanced ? 1.22 : 1;
    setParam(outputGain.gain, makeupGain);

    // The native video controls remain the sole master volume control.

    if (context.state !== "running") {
      await context.resume();
    }

    return true;
  } catch (error) {
    console.warn("Could not apply audio effects:", error);
    if (notice) {
      notice.textContent =
        "Audio processing could not start. Try disabling the audio effects.";
    }
    return false;
  }
}

let activeVideoHls = null;
let activeVideoPlaybackWatchdog = null;
const activeVideoRecoveryTimers = new Set();

function clearActiveVideoRecoveryTimers() {
  activeVideoRecoveryTimers.forEach(timer => clearTimeout(timer));
  activeVideoRecoveryTimers.clear();

  if (activeVideoPlaybackWatchdog !== null) {
    clearInterval(activeVideoPlaybackWatchdog);
    activeVideoPlaybackWatchdog = null;
  }
}

function disposeActiveVideoHls() {
  clearActiveVideoRecoveryTimers();
  if (activeVideoHls) {
    try {
      activeVideoHls.destroy();
    } catch (error) {
      console.warn("Could not dispose HLS player:", error);
    }
    activeVideoHls = null;
  }
}


async function runHlsBitrateTest(videoId, button, output) {
  if (!button || !output) return;

  button.disabled = true;
  button.textContent = "Measuring…";
  output.textContent = "Downloading sample segments from each quality…";

  const masterUrl =
    API_BASE + "/v1/videos/" + videoId + "/hls/master.m3u8";

  try {
    const masterResponse = await fetch(masterUrl, {
      credentials: "include",
      cache: "no-store"
    });

    if (!masterResponse.ok) {
      throw new Error(
        "Could not load HLS master playlist (HTTP " +
        masterResponse.status + ")."
      );
    }

    const masterText = await masterResponse.text();
    const masterLines = masterText.split(/\r?\n/);
    const renditions = [];
    let pendingInfo = null;

    for (const rawLine of masterLines) {
      const line = rawLine.trim();
      if (!line) continue;

      if (line.startsWith("#EXT-X-STREAM-INF:")) {
        const bandwidth = Number(
          line.match(/BANDWIDTH=(\d+)/)?.[1] || 0
        );
        const resolution = line.match(/RESOLUTION=(\d+)x(\d+)/);

        pendingInfo = {
          bandwidth,
          width: resolution ? Number(resolution[1]) : 0,
          height: resolution ? Number(resolution[2]) : 0
        };
      } else if (!line.startsWith("#") && pendingInfo) {
        renditions.push({
          ...pendingInfo,
          playlistUrl: new URL(line, masterUrl).href
        });
        pendingInfo = null;
      }
    }

    if (!renditions.length) {
      throw new Error("No quality renditions found.");
    }

    const results = [];

    for (const rendition of renditions) {
      const playlistResponse = await fetch(rendition.playlistUrl, {
        credentials: "include",
        cache: "no-store"
      });

      if (!playlistResponse.ok) {
        throw new Error(
          rendition.height + "p playlist returned HTTP " +
          playlistResponse.status + "."
        );
      }

      const playlistText = await playlistResponse.text();
      const lines = playlistText.split(/\r?\n/);
      const segments = [];
      let pendingDuration = null;

      for (const rawLine of lines) {
        const line = rawLine.trim();
        if (!line) continue;

        if (line.startsWith("#EXTINF:")) {
          pendingDuration = Number(line.slice(8).split(",")[0]);
        } else if (!line.startsWith("#") && pendingDuration !== null) {
          if (Number.isFinite(pendingDuration) && pendingDuration > 0) {
            segments.push({
              url: new URL(line, rendition.playlistUrl).href,
              duration: pendingDuration
            });
          }
          pendingDuration = null;
          if (segments.length >= 2) break;
        }
      }

      if (!segments.length) {
        throw new Error(rendition.height + "p has no testable segments.");
      }

      let totalBytes = 0;
      let totalDuration = 0;

      for (let i = 0; i < segments.length; i++) {
        output.textContent =
          "Testing " + rendition.height + "p · segment " +
          (i + 1) + " of " + segments.length + "…";

        const response = await fetch(segments[i].url, {
          credentials: "include",
          cache: "no-store"
        });

        if (!response.ok) {
          throw new Error(
            rendition.height + "p segment returned HTTP " +
            response.status + "."
          );
        }

        const bytes = (await response.arrayBuffer()).byteLength;
        if (!bytes) throw new Error("An empty segment was returned.");

        totalBytes += bytes;
        totalDuration += segments[i].duration;
      }

      results.push({
        height: rendition.height,
        width: rendition.width,
        advertised: rendition.bandwidth / 1000,
        measured: totalBytes * 8 / totalDuration / 1000,
        segments: segments.length,
        bytes: totalBytes
      });
    }

    results.sort((a, b) => a.height - b.height);

    const rows = results.map(r => `
      <div class="hls-test-result-row">
        <strong>${r.height}p</strong>
        <span>Advertised: ${Math.round(r.advertised)} kbps</span>
        <span>Measured: ${Math.round(r.measured)} kbps</span>
        <span>${r.segments} segments · ${(r.bytes / 1024).toFixed(0)} KB</span>
      </div>
    `).join("");

    const low = results[0];
    const high = results[results.length - 1];
    const ratio = low.measured > 0 ? high.measured / low.measured : 0;

    const verdict = results.length < 2
      ? "Only one rendition is available."
      : ratio >= 1.15
        ? "PASS: highest quality delivered " + ratio.toFixed(2) +
          "× the measured bitrate of the lowest quality."
        : "INCONCLUSIVE: no clear bitrate increase in these samples. " +
          "Try a longer video with more visual movement.";

    output.innerHTML = `
      <div class="hls-test-results">
        ${rows}
        <p class="hls-test-verdict">${verdict}</p>
        <small>Measured from downloaded MPEG-TS segments, including audio and container overhead. Actual values vary with content.</small>
      </div>
    `;
  } catch (error) {
    output.textContent = "Quality test failed: " + error.message;
  } finally {
    button.disabled = false;
    button.textContent = "Test quality bitrates";
  }
}

function setupAdaptiveVideoPlayer(player, videoId, mp4Url, notice) {
  if (!player) return;

  const quality = $("#playerQuality");
  const audioTrack = $("#playerAudioTrack");
  const hlsUrl =
    API_BASE + "/v1/videos/" + videoId + "/hls/master.m3u8";

  if (quality) {
    quality.disabled = true;
    quality.innerHTML = '<option value="auto">Checking qualities…</option>';
  }

  if (audioTrack) {
    audioTrack.disabled = true;
    audioTrack.innerHTML = '<option value="">Loading audio tracks…</option>';
  }

  let hlsInstance = null;
  let fallbackStarted = false;

  const useMp4Fallback = message => {
    if (fallbackStarted) return;
    fallbackStarted = true;
    clearActiveVideoRecoveryTimers();

    const wasPlaying = !player.paused;
    const resumeAt = Number(player.currentTime) || 0;

    if (hlsInstance) {
      try {
        hlsInstance.destroy();
      } catch (error) {
        console.warn("Could not stop HLS:", error);
      }
      if (activeVideoHls === hlsInstance) activeVideoHls = null;
      hlsInstance = null;
    }

    if (quality) {
      quality.innerHTML = '<option value="mp4">Standard MP4</option>';
      quality.disabled = true;
      quality.title = "Adaptive quality is unavailable for this video.";
    }

    if (audioTrack) {
      audioTrack.innerHTML = '<option value="">Standard MP4 · default audio</option>';
      audioTrack.disabled = true;
      audioTrack.title = "Alternate audio tracks are unavailable in MP4 fallback.";
    }

    if (message && notice) notice.textContent = message;

    const activeLabel = $("#playerActiveQuality");
    if (activeLabel) {
      activeLabel.textContent = "Currently delivered: standard MP4 fallback.";
    }

    player.addEventListener("loadedmetadata", () => {
      if (resumeAt > 0 && Number.isFinite(player.duration)) {
        player.currentTime = Math.min(
          resumeAt,
          Math.max(0, player.duration - 0.1)
        );
      }

      if (wasPlaying || videoAutoplayEnabled) {
        player.play().catch(() => {
          if (notice) notice.textContent =
            "Press Play to continue with standard video playback.";
        });
      }
    }, { once: true });

    player.src = mp4Url;
    player.load();
  };

  const HlsClass = window.Hls;

  if (HlsClass && HlsClass.isSupported()) {
    const hls = new HlsClass({
      enableWorker: true,
      xhrSetup(xhr) {
        xhr.withCredentials = true;
      }
    });

    hlsInstance = hls;
    activeVideoHls = hls;

    const renderAudioTrackOptions = () => {
      if (!audioTrack) return;

      const tracks = Array.isArray(hls.audioTracks) ? hls.audioTracks : [];
      audioTrack.replaceChildren();

      const addOption = (label, value) => {
        const option = document.createElement("option");
        option.value = String(value);
        option.textContent = label;
        audioTrack.appendChild(option);
      };

      if (!tracks.length) {
        addOption("No separate audio tracks", "");
        audioTrack.disabled = true;
        audioTrack.title = "This video has no separate HLS audio tracks.";
        return;
      }

      if (tracks.length > 1) {
        addOption("Auto · Default", -1);
      }

      tracks.forEach((track, index) => {
        const name = String(track.name || "").trim();
        const language = String(track.lang || track.language || "").trim();
        let label = name || language || ("Audio " + (index + 1));

        if (
          language &&
          name &&
          language.toLowerCase() !== name.toLowerCase()
        ) {
          label += " (" + language + ")";
        }

        addOption(label, index);
      });

      const current = Number(hls.audioTrack);
      if (Number.isInteger(current) && current >= 0 && current < tracks.length) {
        audioTrack.value = String(current);
      } else {
        audioTrack.value = tracks.length === 1 ? "0" : "-1";
      }

      audioTrack.disabled = tracks.length === 1;
      audioTrack.title = tracks.length === 1
        ? "Only one audio track is available."
        : "Choose the audio language or use the default track.";
    };

    if (audioTrack) {
      audioTrack.onchange = () => {
        if (hlsInstance !== hls || fallbackStarted) return;

        const selected = Number(audioTrack.value);
        const count = Array.isArray(hls.audioTracks) ? hls.audioTracks.length : 0;

        if (selected === -1) {
          hls.audioTrack = -1;
        } else if (
          Number.isInteger(selected) &&
          selected >= 0 &&
          selected < count
        ) {
          hls.audioTrack = selected;
        }
      };
    }

    hls.on(HlsClass.Events.AUDIO_TRACKS_UPDATED, () => {
      if (hlsInstance === hls && !fallbackStarted) {
        renderAudioTrackOptions();
      }
    });

    hls.on(HlsClass.Events.AUDIO_TRACK_SWITCHED, (_event, data) => {
      if (
        hlsInstance === hls &&
        !fallbackStarted &&
        audioTrack &&
        Number.isInteger(Number(data?.id))
      ) {
        const selected = String(Number(data.id));
        if ([...audioTrack.options].some(option => option.value === selected)) {
          audioTrack.value = selected;
        }
      }
    });

    hls.on(HlsClass.Events.FRAG_LOADED, (_event, data) => {
      const frag = data?.frag;
      const levelIndex = Number(frag?.level);
      const bytes = Number(
        data?.stats?.total ||
        data?.stats?.loaded ||
        frag?.byteLength ||
        0
      );
      const duration = Number(frag?.duration);

      if (
        !Number.isInteger(levelIndex) ||
        levelIndex < 0 ||
        !Number.isFinite(bytes) ||
        bytes <= 0 ||
        !Number.isFinite(duration) ||
        duration <= 0
      ) return;

      if (frag?.type && frag.type !== "main") return;

      const height = Number(hls.levels[levelIndex]?.height) || 0;
      const measuredKbps = Math.round(bytes * 8 / duration / 1000);
      const label = $("#playerActiveQuality");

      if (label) {
        label.textContent =
          "Currently delivered: " +
          (height ? height + "p" : "HLS") +
          " · approximately " + measuredKbps + " kbps per segment";
      }
    });

    let networkRecoveryAttempts = 0;
    let mediaRecoveryAttempts = 0;
    let recoveryTimer = null;
    let recoveryPending = false;
    let waitingSince = 0;

    const clearScheduledRecovery = () => {
      if (recoveryTimer !== null) {
        clearTimeout(recoveryTimer);
        activeVideoRecoveryTimers.delete(recoveryTimer);
        recoveryTimer = null;
      }
      recoveryPending = false;
    };

    const requestHlsRecovery = kind => {
      if (hlsInstance !== hls || fallbackStarted || recoveryPending) return;

      const isNetwork = kind === "network";
      const attempts = isNetwork
        ? networkRecoveryAttempts
        : mediaRecoveryAttempts;
      const limit = isNetwork ? 3 : 2;

      if (attempts >= limit) {
        useMp4Fallback(
          "Adaptive playback could not recover. Continuing with standard MP4."
        );
        return;
      }

      const attempt = isNetwork
        ? ++networkRecoveryAttempts
        : ++mediaRecoveryAttempts;

      const delays = isNetwork
        ? [1000, 2500, 5000]
        : [750, 1750];

      const delay = delays[attempt - 1];
      recoveryPending = true;

      if (notice) {
        notice.textContent = isNetwork
          ? `Connection interrupted. Retrying adaptive playback (${attempt}/${limit})…`
          : `Recovering the video decoder (${attempt}/${limit})…`;
      }

      const timer = setTimeout(() => {
        activeVideoRecoveryTimers.delete(timer);
        if (recoveryTimer === timer) recoveryTimer = null;
        recoveryPending = false;

        if (hlsInstance !== hls || fallbackStarted) return;

        try {
          if (isNetwork) {
            hls.startLoad();
          } else {
            hls.recoverMediaError();
          }
        } catch (error) {
          console.warn("HLS recovery failed:", error);
          useMp4Fallback(
            "Adaptive playback recovery failed. Using standard MP4."
          );
        }
      }, delay);

      recoveryTimer = timer;
      activeVideoRecoveryTimers.add(timer);
    };

    const markVideoWaiting = () => {
      if (
        hlsInstance === hls &&
        !fallbackStarted &&
        !player.paused &&
        !player.ended &&
        !waitingSince
      ) {
        waitingSince = Date.now();
      }
    };

    const resetVideoRecovery = () => {
      waitingSince = 0;
      clearScheduledRecovery();
      networkRecoveryAttempts = 0;
      mediaRecoveryAttempts = 0;
    };

    player.addEventListener("waiting", markVideoWaiting);
    player.addEventListener("stalled", markVideoWaiting);
    player.addEventListener("playing", resetVideoRecovery);

    activeVideoPlaybackWatchdog = setInterval(() => {
      if (
        hlsInstance !== hls ||
        fallbackStarted ||
        player.paused ||
        player.ended ||
        !waitingSince
      ) {
        return;
      }

      if (Date.now() - waitingSince >= 12000) {
        waitingSince = Date.now();
        requestHlsRecovery("network");
      }
    }, 4000);

    if (quality) {
      quality.onchange = () => {
        if (hlsInstance !== hls || fallbackStarted) return;
        const selected = quality.value;
        const selectedLevel = selected === "auto" ? -1 : Number(selected);

        // Conservative switch: preserve buffered audio and video.
        // The new quality is used for subsequently loaded segments.
        if (
          selectedLevel !== -1 &&
          (!Number.isInteger(selectedLevel) ||
           selectedLevel < 0 ||
           selectedLevel >= hls.levels.length)
        ) {
          return;
        }

        // Keep the manual target for future downloads and request it
        // for the next playback fragment so pre-buffered quality changes sooner.
        hls.loadLevel = selectedLevel;
        hls.nextLevel = selectedLevel;

        const requestedLabel = $("#playerRequestedQuality");
        if (requestedLabel) {
          if (selectedLevel === -1) {
            requestedLabel.textContent = "Requested: Auto · adaptive";
          } else {
            const height = Number(hls.levels[selectedLevel]?.height) || 0;
            requestedLabel.textContent =
              "Requested: " + (height ? height + "p" : "manual quality") +
              " · applying at the next fragment";
          }
        }
        if (notice) {
          if (selected === "auto") {
            notice.textContent =
              "Automatic quality selected. Quality will adapt to connection speed.";
          } else {
            const height = Number(hls.levels[selectedLevel]?.height) || 0;
            notice.textContent =
              `Switching to ${height ? height + "p" : "selected quality"} after buffered video.`;
          }
        }
      };
    }

    hls.on(HlsClass.Events.MEDIA_ATTACHED, () => {
      if (!fallbackStarted) hls.loadSource(hlsUrl);
    });

    hls.on(HlsClass.Events.MANIFEST_PARSED, () => {
      if (fallbackStarted) return;

      const levels = hls.levels || [];

      if (!levels.length) {
        useMp4Fallback("No adaptive video qualities found. Using standard MP4.");
        return;
      }

      if (quality) {
        const options = levels.map((level, index) => {
          const height = Number(level.height) || 0;
          const bandwidth = Number(level.bitrate) || 0;
          const label = height
            ? height + "p"
            : "Quality " + (index + 1);

          return `<option value="${index}">${label}${
            bandwidth ? " · " + Math.round(bandwidth / 1000) + " kbps" : ""
          }</option>`;
        }).join("");

        quality.innerHTML =
          '<option value="auto">Auto · Adaptive</option>' + options;
        quality.value = "auto";
        quality.disabled = false;
        quality.title = "Choose automatic or manual video quality.";
      }

      renderAudioTrackOptions();

      if (videoAutoplayEnabled) {
        player.play().catch(() => {
          if (notice) notice.textContent =
            "Adaptive video is ready. Press Play to start.";
        });
      }
    });

    hls.on(HlsClass.Events.ERROR, (_event, data) => {
      if (!data.fatal || fallbackStarted) return;

      const responseCode = Number(
        data.response?.code || data.response?.status || 0
      );

      // A missing adaptive manifest is unlikely to recover by retrying.
      if (responseCode === 404) {
        useMp4Fallback("Adaptive stream unavailable. Using standard MP4.");
        return;
      }

      if (
        data.type === HlsClass.ErrorTypes.NETWORK_ERROR ||
        responseCode >= 500
      ) {
        requestHlsRecovery("network");
        return;
      }

      if (data.type === HlsClass.ErrorTypes.MEDIA_ERROR) {
        requestHlsRecovery("media");
        return;
      }

      useMp4Fallback("Adaptive playback failed. Using standard MP4.");
    });

    hls.attachMedia(player);
    return;
  }

  if (player.canPlayType("application/vnd.apple.mpegurl")) {
    if (audioTrack) {
      audioTrack.innerHTML = '<option value="">Browser-managed audio tracks</option>';
      audioTrack.disabled = true;
      audioTrack.title = "This browser manages native HLS audio tracks.";
    }

    if (quality) {
      quality.innerHTML =
        '<option value="auto">Auto · Browser managed</option>';
      quality.disabled = true;
      quality.title =
        "This browser manages adaptive quality automatically.";
    }

    player.addEventListener("error", () => {
      useMp4Fallback("Native adaptive playback unavailable. Using MP4.");
    }, { once: true });

    player.src = hlsUrl;
    player.load();

    if (videoAutoplayEnabled) {
      player.play().catch(() => {
        if (notice) notice.textContent =
          "Adaptive video is ready. Press Play to start.";
      });
    }

    return;
  }

  useMp4Fallback("Adaptive streaming is unsupported. Using standard MP4.");
}



async function loadVideoOwnerProfile(videoId) {
  const root = $("#videoOwnerChannel");
  if (!root) return;

  root.innerHTML = '<span class="sub">Loading channel…</span>';

  try {
    const response = await fetch(
      API_BASE + "/v1/videos/" +
        Number(videoId) + "/owner",
      { credentials: "include" }
    );

    const data = await response.json().catch(() => ({}));
    if (!response.ok || !data.profile) {
      throw new Error(data.error || "Could not load channel information.");
    }

    const profile = data.profile;
    const displayName = String(profile.display_name || profile.username || "Creator");
    const initial = displayName.trim().charAt(0).toUpperCase() || "K";
    const avatarUrl = String(profile.avatar_url || "");
    const safeAvatar = /^https?:\/\//i.test(avatarUrl);

    const avatar = safeAvatar
      ? `<img src="${esc(avatarUrl)}" alt="" loading="lazy">`
      : `<span>${esc(initial)}</span>`;

    let action = "";

    if (profile.is_owner) {
      action = '<span class="video-owner-own-label">Your channel</span>';
    } else if (authUser) {
      action = `
        <button type="button"
          class="${profile.is_following ? "soft" : "primary"}"
          id="videoOwnerFollow"
          aria-pressed="${Boolean(profile.is_following)}">
          ${profile.is_following ? "Subscribed" : "Subscribe"}
        </button>`;
    } else {
      action = `
        <button type="button" class="primary" id="videoOwnerSignIn">
          Subscribe
        </button>`;
    }

    root.innerHTML = `
      <div class="video-owner-avatar">${avatar}</div>
      <div class="video-owner-details">
        <strong>${esc(displayName)}</strong>
        <span class="sub">@${esc(profile.username)}</span>
        <span class="video-owner-subscribers" id="videoOwnerSubscriberCount">
          ${Number(profile.follower_count || 0).toLocaleString()} subscribers
        </span>
      </div>
      <div class="video-owner-action">${action}</div>`;

    $("#videoOwnerSignIn")?.addEventListener("click", () => {
      showAuthModal("login");
    });

    $("#videoOwnerFollow")?.addEventListener("click", async event => {
      const button = event.currentTarget;
      if (button.disabled) return;

      const wasFollowing = Boolean(profile.is_following);
      button.disabled = true;

      try {
        const followResponse = await fetch(
          API_BASE + "/v1/profiles/" +
            encodeURIComponent(profile.username) + "/follow",
          {
            method: wasFollowing ? "DELETE" : "POST",
            credentials: "include"
          }
        );

        const result = await followResponse.json().catch(() => ({}));
        if (!followResponse.ok) {
          throw new Error(result.error || "Could not update subscription.");
        }

        profile.is_following = !wasFollowing;
        profile.follower_count = Math.max(
          0,
          Number(profile.follower_count || 0) + (wasFollowing ? -1 : 1)
        );

        button.textContent = profile.is_following ? "Subscribed" : "Subscribe";
        button.classList.toggle("primary", !profile.is_following);
        button.classList.toggle("soft", profile.is_following);
        button.setAttribute("aria-pressed", String(profile.is_following));

        const count = $("#videoOwnerSubscriberCount");
        if (count) {
          count.textContent =
            Number(profile.follower_count).toLocaleString() + " subscribers";
        }

        if (typeof loadFollowingFeed === "function") {
          loadFollowingFeed().catch(() => {});
        }
      } catch (error) {
        const notice = $("#playerNotice");
        if (notice) notice.textContent = error.message;
      } finally {
        button.disabled = false;
      }
    });

    const image = root.querySelector(".video-owner-avatar img");
    image?.addEventListener("error", () => {
      const fallback = document.createElement("span");
      fallback.textContent = initial;
      image.replaceWith(fallback);
    });
  } catch (error) {
    root.innerHTML = `<span class="sub">${esc(error.message)}</span>`;
  }
}


function liveReplayProgressStorageKey(broadcastId){
  const id=Number(broadcastId);
  if(!Number.isSafeInteger(id)||id<=0) return null;

  const accountId=Number(authUser?.id||0);
  const accountKey=Number.isSafeInteger(accountId)&&accountId>0
    ? "user-"+accountId
    : "guest";

  return "katzbox:live-replay-progress:v1:"+accountKey+":"+id;
}

function readLiveReplayProgress(broadcastId){
  const key=liveReplayProgressStorageKey(broadcastId);
  if(!key) return null;

  try{
    const value=JSON.parse(localStorage.getItem(key)||"null");
    if(!value||Number(value.broadcast_id)!==Number(broadcastId)) return null;

    const videoId=Number(value.video_id);
    const currentTime=Number(value.current_time);

    if(!Number.isSafeInteger(videoId)||videoId<=0||
       !Number.isFinite(currentTime)||currentTime<0||currentTime>7200){
      return null;
    }

    return {
      video_id:videoId,
      current_time:currentTime,
      updated_at:Number(value.updated_at)||0
    };
  }catch(error){
    return null;
  }
}

const liveReplayProgressSyncQueues = new Map();

function queueLiveReplayProgressRequest(broadcastId, operation){
  const key=liveReplayProgressStorageKey(broadcastId);
  if(!key) return Promise.resolve();

  const previous=liveReplayProgressSyncQueues.get(key)||Promise.resolve();
  const current=previous.catch(()=>{}).then(operation).catch(()=>{});

  liveReplayProgressSyncQueues.set(key,current);
  current.then(()=>{
    if(liveReplayProgressSyncQueues.get(key)===current){
      liveReplayProgressSyncQueues.delete(key);
    }
  });

  return current;
}

function syncLiveReplayProgressToServer(broadcastId,progress){
  if(!Number(authUser?.id)) return Promise.resolve();

  return queueLiveReplayProgressRequest(broadcastId,async()=>{
    const response=await fetch(
      API_BASE + "/v1/videos/replays/"+Number(broadcastId)+"/progress",
      {
        method:"PUT",
        credentials:"include",
        keepalive:true,
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({
          video_id:Number(progress.video_id),
          current_time:Number(progress.current_time)
        })
      }
    );

    if(!response.ok){
      throw new Error("Could not sync replay progress.");
    }
  });
}

function clearLiveReplayProgress(broadcastId){
  const key=liveReplayProgressStorageKey(broadcastId);
  if(!key) return;

  try{
    localStorage.removeItem(key);
  }catch(error){
    console.warn("Could not clear replay progress:",error);
  }

  if(Number(authUser?.id)){
    queueLiveReplayProgressRequest(broadcastId,async()=>{
      const response=await fetch(
        API_BASE + "/v1/videos/replays/"+Number(broadcastId)+"/progress",
        {
          method:"DELETE",
          credentials:"include",
          keepalive:true
        }
      );

      if(!response.ok){
        throw new Error("Could not clear server replay progress.");
      }
    });
  }
}

function formatLiveReplayTime(seconds){
  const value=Math.max(0,Math.floor(Number(seconds)||0));
  const hours=Math.floor(value/3600);
  const minutes=Math.floor((value%3600)/60);
  const remainder=value%60;

  return hours>0
    ? hours+":"+String(minutes).padStart(2,"0")+":"+String(remainder).padStart(2,"0")
    : minutes+":"+String(remainder).padStart(2,"0");
}

function openVideoPlayer(video, short=false, replayQueue=null, replayResume=null, dockResume=null){
  disposePlayerAudioProcessing();
  disposeActiveVideoHls();
  disposePlayerSubtitles();
  const replayPlaybackQueue=Array.isArray(replayQueue)
    ? replayQueue.filter(item=>
        item && Number.isSafeInteger(Number(item.id)) && Number(item.id)>0
      )
    : [];
  let replayPlaybackIndex=replayPlaybackQueue.length
    ? replayPlaybackQueue.findIndex(item=>Number(item.id)===Number(video.id))
    : -1;
  if(replayPlaybackQueue.length&&replayPlaybackIndex<0) replayPlaybackIndex=0;

  const replayBroadcastId=Number(
    replayPlaybackQueue[0]?.live_broadcast_id||video.live_broadcast_id||0
  );
  const initialReplayResumeTime=Number(replayResume?.currentTime)||0;
  let lastReplayProgressWrite=0;
  let suppressReplayPauseSave=false;

  let currentPlaybackVideo=video;
  let id=Number(video.id);
  let streamUrl=API_BASE + "/v1/videos/"+id+"/stream";
  const posterUrl=API_BASE + "/v1/videos/"+id+"/poster";
  activeSocialVideo=video;

  mediaDockSetSavedState("video",{
    video,short,replayQueue,
    position:dockResume?.position ?? replayResume?.currentTime ?? 0
  });
  showMediaDock("video", video.title || "Now playing", `<button class="modal-close" id="videoPlayerClose">×</button>
    <div class="channel-video-player ${short?"channel-video-player-short":""}">
      <video id="katzVideoPlayer" controls ${videoAutoplayEnabled && !dockResume?.restore ? "autoplay" : ""}
        playsinline crossorigin="use-credentials"
        poster="${posterUrl}"></video>
      <button class="player-settings-toggle" type="button"
        id="playerSettingsToggle" aria-label="Playback settings"
        aria-controls="playerSettingsPopover" aria-expanded="false"
        title="Playback settings">⚙</button>

      <div class="player-settings-popover" id="playerSettingsPopover"
        role="dialog" aria-label="Playback settings" hidden>
        <div class="player-popover-heading">
          <div>
            <strong>Playback settings</strong>
            <span>Customize your viewing experience</span>
          </div>
          <button type="button" class="player-settings-close"
            id="playerSettingsClose" aria-label="Close settings">×</button>
        </div>

        <div class="player-settings-grid">
          <label class="player-setting-field">
            <span>Video quality</span>
            <select id="playerQuality" class="search">
              <option value="auto">Checking…</option>
            </select>
          </label>

          <label class="player-setting-field">
            <span>Playback speed</span>
            <select id="playerSpeed" class="search">
              ${[0.25,0.5,0.75,1,1.25,1.5,1.75,2].map(n=>
                `<option value="${n}" ${n===1?"selected":""}>${n}×</option>`
              ).join("")}
            </select>
          </label>

          <label class="player-setting-field">
            <span>Audio language</span>
            <select id="playerAudioTrack" class="search">
              <option value="">Loading…</option>
            </select>
          </label>

          <label class="player-setting-field">
            <span>Subtitles</span>
            <select id="playerSubtitles" class="search">
              <option value="">Loading…</option>
            </select>
          </label>

          <label class="player-setting-field">
            <span>Sleep timer</span>
            <select id="playerSleep" class="search">
              <option value="0">Off</option>
              <option value="5">5 minutes</option>
              <option value="15">15 minutes</option>
              <option value="30">30 minutes</option>
              <option value="45">45 minutes</option>
              <option value="60">60 minutes</option>
            </select>
          </label>
        </div>

        <div class="player-popover-divider"></div>

        <div class="player-popover-toggles">
          <label class="player-toggle-card">
            <input type="checkbox" id="playerAutoplay"
              ${videoAutoplayEnabled?"checked":""}>
            <span class="player-toggle-copy">
              <strong>Autoplay</strong>
              <small>Play the next item automatically</small>
            </span>
          </label>

          <label class="player-toggle-card">
            <input type="checkbox" id="playerDim">
            <span class="player-toggle-copy">
              <strong>Dim background</strong>
              <small>Reduce distractions</small>
            </span>
          </label>

          <label class="player-toggle-card">
            <input type="checkbox" id="playerBalancedVolume">
            <span class="player-toggle-copy">
              <strong>Balanced volume</strong>
              <small>Reduce sudden loudness differences</small>
            </span>
          </label>

          <label class="player-toggle-card">
            <input type="checkbox" id="playerVoiceBoost">
            <span class="player-toggle-copy">
              <strong>Voice boost</strong>
              <small>Enhance speech clarity</small>
            </span>
          </label>
        </div>

        <div class="player-popover-divider"></div>

        <div class="player-quality-diagnostics">
          <button class="soft" type="button" id="playerQualityTest">
            Test quality bitrates
          </button>
          <span class="sub" id="playerActiveQuality">
            Waiting for first HLS segment…
          </span>
          <span class="sub" id="playerRequestedQuality">
            Requested: Auto · adaptive
          </span>
          <div id="playerQualityTestResult" class="player-quality-test-result"></div>
        </div>
      </div>
    </div>
    ${playlistPlaybackQueue.length>1 ? `
      <div class="playlist-player-controls">
        <button class="soft" id="playlistPlayerPrevious" ${playlistPlaybackIndex<=0?"disabled":""}>◀ Previous</button>
        <span class="sub">Playlist item ${playlistPlaybackIndex+1} of ${playlistPlaybackQueue.length}</span>
        <button class="soft" id="playlistPlayerNext" ${playlistPlaybackIndex>=playlistPlaybackQueue.length-1?"disabled":""}>Next ▶</button>
      </div>` : ""}
    ${replayPlaybackQueue.length>1 ? `
      <div class="playlist-player-controls replay-player-controls">
        <button class="soft" type="button" id="replayPlayerPrevious">◀ Previous segment</button>
        <span class="sub" id="replayPlayerStatus">Replay segment ${replayPlaybackIndex+1} of ${replayPlaybackQueue.length}</span>
        <select class="search" id="replayPlayerSegmentSelect" aria-label="Jump to replay segment">
          ${replayPlaybackQueue.map((segment,index)=>`
            <option value="${index}" ${index===replayPlaybackIndex?"selected":""}>
              Segment ${index+1} · ${channelVideoDuration(segment.duration_ms)} · ${
                segment.created_at && Number.isFinite(Date.parse(segment.created_at))
                  ? new Date(segment.created_at).toLocaleTimeString()
                  : "Recording"
              }
            </option>
          `).join("")}
        </select>
        <button class="soft" type="button" id="replayPlayerNext">Next segment ▶</button>
      </div>` : ""}
    ${playlistQueuePanel()}
    <div class="video-watch-heading">
      <div class="video-watch-title-row">
        <h2 id="playerVideoTitle">${esc(video.title)}</h2>
        <span class="sub" id="playerViewCount">
          ${Number(video.view_count)||0} views
        </span>
      </div>
      <p class="sub video-watch-description" id="playerVideoDescription">${esc(video.description||"")}</p>
    </div>

    <div id="videoOwnerChannel" class="video-owner-row">
      <span class="sub">Loading channel…</span>
    </div>

    <div class="video-social-layout">
      <div id="videoSocial">
        <p class="sub">Loading video interactions…</p>
      </div>
    <div class="player-post-video-tools">
      <div class="player-action-buttons">
        <button class="soft" type="button" id="playerCinemaToggle"
          aria-pressed="${playerCinemaMode}">
          ${playerCinemaMode ? "Exit cinema mode" : "Cinema mode"}
        </button>
        <button class="soft" type="button" id="playerShare">Share</button>
        <button class="soft" type="button" id="playerDownload">Download</button>
        <button class="soft" type="button" id="playerReportToggle">Report</button>
      </div>

      <div id="playerReportForm" hidden class="player-report-form">
        <label for="playerReportReason">Why are you reporting this video?</label>
        <select id="playerReportReason" class="search">
          <option value="spam">Spam or misleading</option>
          <option value="harassment">Harassment or bullying</option>
          <option value="violence">Violence or dangerous content</option>
          <option value="sexual_content">Sexual content</option>
          <option value="copyright">Copyright concern</option>
          <option value="misinformation">False information</option>
          <option value="other">Something else</option>
        </select>
        <textarea id="playerReportDetails" class="search" maxlength="2000"
          placeholder="Additional details (optional)"></textarea>
        <button class="primary" type="button" id="playerReportSubmit">
          Submit report
        </button>
      </div>

      <div class="player-settings-footer">
        <p class="sub" id="playerNotice" aria-live="polite"></p>
      </div>
    </div>
    </div>`);

  const settingsToggle=$("#playerSettingsToggle");
  const settingsPopover=$("#playerSettingsPopover");
  const closeSettings=()=>{
    if(settingsPopover) settingsPopover.hidden=true;
    settingsToggle?.setAttribute("aria-expanded","false");
  };

  settingsToggle?.addEventListener("click",()=>{
    if(!settingsPopover) return;
    settingsPopover.hidden=!settingsPopover.hidden;
    settingsToggle.setAttribute(
      "aria-expanded",String(!settingsPopover.hidden)
    );
  });

  $("#playerSettingsClose")?.addEventListener("click",closeSettings);

  syncPlayerCinemaMode("playerCinemaToggle");
  $("#playerCinemaToggle")?.addEventListener("click", () => {
    togglePlayerCinemaMode("playerCinemaToggle");
  });

  wirePlaylistQueueUI();
  const player=$("#katzVideoPlayer");
  const notice=$("#playerNotice");
  if(dockResume?.restore && !replayPlaybackQueue.length &&
     Number(dockResume.position)>0){
    const seek=()=>{
      if(!player?.isConnected) return;
      const duration=Number(player.duration);
      player.currentTime=Number.isFinite(duration)&&duration>0
        ? Math.min(Number(dockResume.position),Math.max(0,duration-0.25))
        : Number(dockResume.position);
      mediaDockSavePosition(player,true);
    };
    if(player.readyState>=1) seek();
    else player?.addEventListener("loadedmetadata",seek,{once:true});
  }
  let watchedSeconds=0;
  let viewSent=false;
  let viewTimer=null;

  const stopViewTimer=()=>{
    if(viewTimer){
      clearInterval(viewTimer);
      viewTimer=null;
    }
  };

  const startViewTimer=()=>{
    if(viewTimer||viewSent) return;
    viewTimer=setInterval(async()=>{
      if(!player||player.paused||player.ended) return;
      watchedSeconds+=1;
      const duration=Number(player.duration);
      const threshold=Number.isFinite(duration)&&duration>0
        ? Math.min(10,Math.max(1,duration*0.3))
        : 10;
      if(watchedSeconds<threshold) return;

      viewSent=true;
      stopViewTimer();
      try{
        const response=await fetch(
          API_BASE + "/v1/videos/"+id+"/view",
          {
            method:"POST",
            credentials:"include",
            headers:{"X-Katzbox-Viewer":katzViewerKey()}
          }
        );
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"View could not be recorded.");
        if(Number.isFinite(Number(data.view_count))){
          currentPlaybackVideo.view_count=Number(data.view_count);
          const counter=$("#playerViewCount");
          if(counter) counter.textContent=video.view_count+" views";
        }
      }catch(error){
        viewSent=false;
        if(notice) notice.textContent=error.message;
      }
    },1000);
  };



  const saveReplayProgress=(force=false,currentTimeOverride=null)=>{
    if(!replayPlaybackQueue.length||
       !Number.isSafeInteger(replayBroadcastId)||replayBroadcastId<=0||
       !player||player.ended) return;

    const now=Date.now();
    if(!force&&now-lastReplayProgressWrite<5000) return;

    const currentTime=currentTimeOverride===null
      ? Number(player.currentTime)
      : Number(currentTimeOverride);
    if(!Number.isFinite(currentTime)||currentTime<0) return;

    const key=liveReplayProgressStorageKey(replayBroadcastId);
    if(!key) return;

    const progress={
      broadcast_id:replayBroadcastId,
      video_id:Number(currentPlaybackVideo.id),
      current_time:Math.min(currentTime,7200),
      updated_at:now
    };

    try{
      localStorage.setItem(key,JSON.stringify(progress));
      syncLiveReplayProgressToServer(replayBroadcastId,progress);
      lastReplayProgressWrite=now;
    }catch(error){
      console.warn("Could not save replay progress:",error);
    }
  };

  const handleReplayVisibilityChange=()=>{
    if(document.visibilityState==="hidden") saveReplayProgress(true);
  };

  const handleReplayPageHide=()=>saveReplayProgress(true);

  if(replayPlaybackQueue.length){
    player?.addEventListener("timeupdate",()=>saveReplayProgress(false));
    player?.addEventListener("pause",()=>{
      if(suppressReplayPauseSave){
        suppressReplayPauseSave=false;
        return;
      }
      saveReplayProgress(true);
    });
    document.addEventListener("visibilitychange",handleReplayVisibilityChange);
    window.addEventListener("pagehide",handleReplayPageHide);
  }

  const updateReplayPlayerStatus=()=>{
    if(!replayPlaybackQueue.length) return;

    const status=$("#replayPlayerStatus");
    if(status){
      status.textContent=
        "Replay segment "+(replayPlaybackIndex+1)+
        " of "+replayPlaybackQueue.length;
    }

    const previous=$("#replayPlayerPrevious");
    const next=$("#replayPlayerNext");
    const select=$("#replayPlayerSegmentSelect");
    if(previous) previous.disabled=replayPlaybackIndex<=0;
    if(next) next.disabled=replayPlaybackIndex>=replayPlaybackQueue.length-1;
    if(select) select.value=String(replayPlaybackIndex);
  };

  const playReplaySegmentAt=(index)=>{
    if(!player||index<0||index>=replayPlaybackQueue.length) return;

    const nextVideo=replayPlaybackQueue[index];
    if(!nextVideo) return;

    saveReplayProgress(true);
    stopViewTimer();
    watchedSeconds=0;
    viewSent=false;

    replayPlaybackIndex=index;
    currentPlaybackVideo=nextVideo;
    activeSocialVideo=nextVideo;

    id=Number(nextVideo.id);
    streamUrl=API_BASE + "/v1/videos/"+id+"/stream";

    if(!player.paused){
      suppressReplayPauseSave=true;
      player.pause();
    }
    disposeActiveVideoHls();
    disposePlayerSubtitles();
    player.removeAttribute("src");
    player.load();
    player.poster=API_BASE + "/v1/videos/"+id+"/poster";
    saveReplayProgress(true,0);

    const title=$("#playerVideoTitle");
    const description=$("#playerVideoDescription");
    const counter=$("#playerViewCount");

    if(title) title.textContent=nextVideo.title||"Livestream replay";
    if(description) description.textContent=nextVideo.description||"";
    if(counter){
      counter.textContent=(Number(nextVideo.view_count)||0)+" views";
    }

    if(notice){
      notice.textContent=
        "Loading replay segment "+(index+1)+" of "+
        replayPlaybackQueue.length+"…";
    }

    player.addEventListener("canplay",()=>{
      if(currentPlaybackVideo!==nextVideo) return;
      player.play().catch(()=>{
        if(notice) notice.textContent="Press Play to continue the replay.";
      });
    },{once:true});

    setupAdaptiveVideoPlayer(player,id,streamUrl,notice);
    loadPlayerSubtitles(id,player,notice);
    loadVideoOwnerProfile(id);
    loadVideoSocial(id);
    updateReplayPlayerStatus();
  };

  player?.addEventListener("playing",startViewTimer);
  player?.addEventListener("pause",stopViewTimer);
  player?.addEventListener("ended",stopViewTimer);

  $("#playlistPlayerPrevious")?.addEventListener("click", () => {
    playPlaylistVideoAt(playlistPlaybackIndex - 1);
  });

  $("#playlistPlayerNext")?.addEventListener("click", () => {
    playPlaylistVideoAt(playlistPlaybackIndex + 1);
  });

  $("#replayPlayerPrevious")?.addEventListener("click",()=>{
    playReplaySegmentAt(replayPlaybackIndex-1);
  });

  $("#replayPlayerNext")?.addEventListener("click",()=>{
    playReplaySegmentAt(replayPlaybackIndex+1);
  });

  $("#replayPlayerSegmentSelect")?.addEventListener("change",event=>{
    const index=Number(event.currentTarget.value);
    if(Number.isInteger(index)){
      playReplaySegmentAt(index);
    }
  });

  player?.addEventListener("ended",()=>{
    if(!replayPlaybackQueue.length) return;

    if(replayPlaybackIndex<replayPlaybackQueue.length-1){
      playReplaySegmentAt(replayPlaybackIndex+1);
    }else{
      clearLiveReplayProgress(replayBroadcastId);
      if(notice) notice.textContent="Livestream replay finished.";
    }
  });

  player?.addEventListener("ended", () => {
    if (replayPlaybackQueue.length) return;
    if (!playlistPlaybackQueue.length) return;

    if (videoAutoplayEnabled &&
        playlistPlaybackIndex < playlistPlaybackQueue.length - 1) {
      playPlaylistVideoAt(playlistPlaybackIndex + 1);
    } else if (notice && playlistPlaybackIndex >= playlistPlaybackQueue.length - 1) {
      notice.textContent = "Playlist finished. You can replay an item or go back.";
    } else if (notice) {
      notice.textContent = "Video finished. Autoplay is off; use Next to continue.";
    }
  });

  $("#videoPlayerClose").onclick=()=>{
    saveReplayProgress(true);
    document.removeEventListener("visibilitychange",handleReplayVisibilityChange);
    window.removeEventListener("pagehide",handleReplayPageHide);
    stopViewTimer();
    disposePlayerAudioProcessing();
    disposeActiveVideoHls();
    disposePlayerSubtitles();
    playlistPlaybackQueue=[];
    playlistPlaybackIndex=-1;
    player?.pause();
    if(videoSleepTimer){
      clearTimeout(videoSleepTimer);
      videoSleepTimer=null;
    }
    $("#mediaDock")?.classList.remove("video-dimmed");
    resetPlayerCinemaMode();
    clearMediaDock();
  };

  $("#playerReportToggle").onclick=()=>{
    const form=$("#playerReportForm");
    if(form) form.hidden=!form.hidden;
  };

  $("#playerReportSubmit").onclick=async()=>{
    const button=$("#playerReportSubmit");
    const reason=$("#playerReportReason")?.value||"other";
    const details=$("#playerReportDetails")?.value||"";
    button.disabled=true;
    if(notice) notice.textContent="Submitting report…";
    try{
      const response=await fetch(
        API_BASE + "/v1/videos/"+id+"/report",
        {
          method:"POST",
          credentials:"include",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({reason,details})
        }
      );
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not submit report.");
      if(notice) notice.textContent=data.message||"Report submitted for review.";
      $("#playerReportForm").hidden=true;
    }catch(error){
      if(notice) notice.textContent=error.message;
    }finally{
      button.disabled=false;
    }
  };

  $("#playerAutoplay").onchange=e=>{
    videoAutoplayEnabled=e.target.checked;
    if(player) player.autoplay=videoAutoplayEnabled;
  };

  $("#playerSpeed").onchange=e=>{
    if(player) player.playbackRate=Number(e.target.value);
  };

  const updatePlayerAudioEffects=async()=>{
    const balanced=$("#playerBalancedVolume")?.checked===true;
    const voice=$("#playerVoiceBoost")?.checked===true;
    const applied=await applyPlayerAudioProcessing(
      player,balanced,voice,notice
    );

    if(!applied){
      const balancedControl=$("#playerBalancedVolume");
      const voiceControl=$("#playerVoiceBoost");
      if(balancedControl) balancedControl.checked=false;
      if(voiceControl) voiceControl.checked=false;
    }else if(notice){
      if(balanced&&voice){
        notice.textContent="Balanced volume and voice boost are enabled.";
      }else if(balanced){
        notice.textContent="Balanced volume is enabled.";
      }else if(voice){
        notice.textContent="Voice boost is enabled.";
      }else{
        notice.textContent="Audio effects are turned off.";
      }
    }
  };

  $("#playerBalancedVolume").onchange=updatePlayerAudioEffects;
  $("#playerVoiceBoost").onchange=updatePlayerAudioEffects;

  $("#playerDim").onchange=e=>{
    $("#mediaDock")?.classList.toggle("video-dimmed",e.target.checked);
  };

  $("#playerSleep").onchange=e=>{
    if(videoSleepTimer){
      clearTimeout(videoSleepTimer);
      videoSleepTimer=null;
    }
    const minutes=Number(e.target.value);
    if(minutes>0){
      videoSleepTimer=setTimeout(()=>{
        player?.pause();
        if(notice) notice.textContent="Sleep timer finished. Playback paused.";
        videoSleepTimer=null;
      },minutes*60*1000);
      if(notice) notice.textContent=`Playback will pause in ${minutes} minutes.`;
    }else if(notice){
      notice.textContent="Sleep timer turned off.";
    }
  };

  $("#playerShare").onclick=async()=>{
    const shareData={
      title:currentPlaybackVideo.title||"Katz-box video",
      text:currentPlaybackVideo.description||"",
      url:streamUrl
    };
    try{
      if(navigator.share){
        await navigator.share(shareData);
      }else if(navigator.clipboard?.writeText){
        await navigator.clipboard.writeText(streamUrl);
        if(notice) notice.textContent="Video link copied.";
      }else if(notice){
        notice.textContent="Sharing is not supported by this browser.";
      }
    }catch(error){
      if(error.name!=="AbortError"&&notice)
        notice.textContent="Could not share this video.";
    }
  };

  $("#playerDownload").onclick=async e=>{
    const button=e.currentTarget;
    button.disabled=true;
    if(notice) notice.textContent="Preparing video download…";
    try{
      const response=await fetch(streamUrl,{credentials:"include"});
      if(!response.ok)
        throw new Error("Download unavailable or permission denied.");
      const blob=await response.blob();
      const objectUrl=URL.createObjectURL(blob);
      const link=document.createElement("a");
      link.href=objectUrl;
      link.download=(String(currentPlaybackVideo.title||"katz-video")
        .replace(/[^a-z0-9_-]+/gi,"-").replace(/^-|-$/g,"")||"katz-video")+".mp4";
      document.body.appendChild(link);
      link.click();
      link.remove();
      setTimeout(()=>URL.revokeObjectURL(objectUrl),60000);
      if(notice) notice.textContent="Download started.";
    }catch(error){
      if(notice) notice.textContent=error.message||"Could not download video.";
    }finally{
      button.disabled=false;
    }
  };

  if(replayPlaybackQueue.length&&initialReplayResumeTime>0){
    player?.addEventListener("loadedmetadata",()=>{
      const duration=Number(player.duration);
      if(Number.isFinite(duration)&&duration>0){
        player.currentTime=Math.min(
          initialReplayResumeTime,
          Math.max(0,duration-0.25)
        );
      }
    },{once:true});
  }

  setupAdaptiveVideoPlayer(player, id, streamUrl, notice);
  loadPlayerSubtitles(id, player, notice);

  $("#playerQualityTest")?.addEventListener("click", () => {
    runHlsBitrateTest(
      id,
      $("#playerQualityTest"),
      $("#playerQualityTestResult")
    );
  });

  loadVideoOwnerProfile(id);
  loadVideoSocial(id);
}

function playShortVideo(video){
  openVideoPlayer(video,true);
}

function discoveryVideoCard(v){
  const id=Number(v.id);
  const short=v.is_short===true || v.is_short==="true";
  return `<article class="discovery-video-card">
    <button class="discovery-video-open" data-discovery-play="${id}" aria-label="Play ${esc(v.title)}">
      <img class="discovery-video-poster" src="${API_BASE}/v1/videos/${id}/poster" alt="" loading="lazy">
      <span class="discovery-video-play">▶</span>
      ${short?'<span class="discovery-video-type">SHORT</span>':''}
    </button>
    <div class="discovery-video-info">
      <strong>${esc(v.title)}</strong>
      <small>Creator #${Number(v.user_id)} · ${short?"Short":"Video"}</small>
      ${v.description?`<p>${esc(v.description)}</p>`:""}
      <button class="soft" type="button" data-add-playlist-content data-content-type="video" data-content-id="${id}">＋ Add to playlist</button>
    </div>
  </article>`;
}

async function loadDiscoveryVideos(){
  if(discoveryVideosLoading) return;
  const roots=[$("#watchVideoGrid"),$("#exploreVideoGrid")].filter(Boolean);
  if(!roots.length) return;
  discoveryVideosLoading=true;
  roots.forEach(root=>root.innerHTML='<div class="empty">Loading creator videos…</div>');
  try{
    const response=await fetch(API_BASE + "/v1/videos",{credentials:"include"});
    const data=await response.json().catch(()=>[]);
    if(!response.ok) throw new Error(data.error||"Could not load creator videos.");
    discoveryVideosData=Array.isArray(data)?data:[];
    const videos=discoveryVideosData.filter(v=>v.status==="ready");
    const normal=videos.filter(v=>!(v.is_short===true || v.is_short==="true"));
    const renderGrid=(root,items,label)=>{
      if(!root || !root.isConnected) return;
      root.innerHTML=items.length?items.map(discoveryVideoCard).join(""):`<div class="empty">${label}</div>`;
      root.querySelectorAll("[data-discovery-play]").forEach(button=>{
        button.addEventListener("click",()=>{
          const id=Number(button.dataset.discoveryPlay);
          channelVideosData=discoveryVideosData;
          playChannelVideo(id);
        });
      });
    };
    renderGrid($("#watchVideoGrid"),normal,"No public creator videos yet. Upload and publish a video from your creator channel.");
    renderGrid($("#exploreVideoGrid"),videos,"No public creator videos yet. Check back when creators publish videos.");
  }catch(error){
    roots.forEach(root=>{
      if(root.isConnected) root.innerHTML=`<div class="empty">${esc(error.message)}<br><button class="soft" data-discovery-retry>Try again</button></div>`;
    });
    $$("[data-discovery-retry]").forEach(button=>button.addEventListener("click",loadDiscoveryVideos));
  }finally{
    discoveryVideosLoading=false;
  }
}

function watch(){
  return explore();
}

function explore(){
  const filters = [
    ["all","All"],["videos","Videos"],["shorts","Shorts"],
    ["live","Live"],["music","Music"],["playlists","Playlists"]
  ];

  return `${header("Discover public media","Search once, or explore the newest and most popular public content.") }
    <section class="watch-search-panel">
      <label class="sr-only" for="watchSearchInput">Search public media</label>
      <input class="search watch-search-input" id="watchSearchInput"
        type="search" maxlength="120" autocomplete="off"
        placeholder="Search videos, Shorts, livestreams, music or playlists…"
        value="${esc(watchSearchQuery)}">
      <div class="watch-search-filters" role="group" aria-label="Filter content">
        ${filters.map(([key,label])=>`
          <button type="button" class="tab ${watchSearchType===key?"active":""}"
            data-watch-search-type="${key}" aria-pressed="${watchSearchType===key}">
            ${label}
          </button>`).join("")}
      </div>
    </section>
    <p class="sub watch-search-status" id="watchSearchStatus" aria-live="polite">
      Showing public videos, Shorts, live broadcasts, music and playlists.
    </p>
    <div id="watchSearchResults" class="watch-search-results">
      <div class="empty">Loading public media…</div>
    </div>`;
}

function isWatchDiscoveryPage(){
  return WATCH_NAV_TABS.has(tab);
}

function watchSearchVideoCard(video){
  const id = Number(video.id);
  const isShort = video.is_short === true || video.is_short === "true";
  const ms = Math.max(0,Number(video.duration_ms)||0);
  const duration = Math.floor(ms/60000)+":"+
    String(Math.floor(ms/1000)%60).padStart(2,"0");

  return `<article class="watch-search-result">
    <button class="watch-search-result-open" type="button"
      data-watch-search-video="${id}" aria-label="Play ${esc(video.title||"Video")}">
      <img src="${API_BASE}/v1/videos/${id}/poster" alt="" loading="lazy">
      <span class="watch-search-play">▶</span>
      ${isShort?'<span class="discovery-video-type">SHORT</span>':''}
    </button>
    <div class="watch-search-result-info">
      <strong>${esc(video.title||"Untitled video")}</strong>
      <small>@${esc(video.username||"creator")} · ${isShort?"Short":"Video"}</small>
      <small>${duration} · ${(Number(video.view_count)||0).toLocaleString()} views</small>
      ${video.description?`<p>${esc(video.description)}</p>`:""}
    </div>
  </article>`;
}

function watchSearchLiveCard(broadcast){
  return `<article class="watch-search-live-result">
    <div class="watch-search-live-top">
      <span class="live-status is-live">● LIVE</span>
      <span class="sub">${Number(broadcast.viewer_count||0).toLocaleString()} watching</span>
    </div>
    <h3>${esc(broadcast.title||"Live broadcast")}</h3>
    <p class="sub">@${esc(broadcast.username||"creator")} · ${esc(broadcast.category||"Other")}</p>
    ${broadcast.description?`<p>${esc(broadcast.description)}</p>`:""}
    <button class="primary" type="button"
      data-watch-search-live="${Number(broadcast.id)}"
      data-watch-search-title="${esc(broadcast.title||"Live broadcast")}">
      Watch live
    </button>
  </article>`;
}

function watchSearchMusicCard(track,index){
  const ms = Math.max(0,Number(track.duration_ms)||0);
  const duration = Math.floor(ms/60000)+":"+
    String(Math.floor(ms/1000)%60).padStart(2,"0");

  return `<article class="watch-search-music-result">
    <div class="watch-search-result-info">
      <strong>♫ ${esc(track.title||"Untitled track")}</strong>
      <small>${esc(track.artist_name||"Unknown artist")}</small>
      <small>${esc(track.track_release_title||"Music release")} · ${duration}</small>
    </div>
    <button class="primary" type="button"
      data-watch-search-music="${index}">▶ Play</button>
  </article>`;
}

function renderWatchSearchResults(){
  const root = $("#watchSearchResults");
  const status = $("#watchSearchStatus");
  if(!root) return;

  const searching = watchSearchQuery.trim().length >= 2;
  const data = searching ? watchSearchResults : watchDiscoveryResults;
  const errors = searching ? watchSearchErrors : watchDiscoveryErrors;

  const allVideos = Array.isArray(data.videos) ? data.videos : [];
  const normal = allVideos.filter(video =>
    video.is_short!==true && video.is_short!=="true"
  );
  const shorts = allVideos.filter(video =>
    video.is_short===true || video.is_short==="true"
  );
  const live = Array.isArray(data.live) ? data.live : [];
  const music = Array.isArray(data.music) ? data.music : [];
  const playlists = Array.isArray(data.playlists) ? data.playlists : [];

  const show = key => watchSearchType==="all" || watchSearchType===key;
  const sections = [];
  let total = 0;

  const addGroup = (key,title,items,html,gridClass) => {
    if(!show(key) || !items.length) return;
    const visible = searching ? items : items.slice(0,12);
    total += visible.length;
    sections.push(`<section class="watch-search-group">
      <h2>${title} <span>${visible.length}</span></h2>
      <div class="${gridClass}">${visible.map(html).join("")}</div>
    </section>`);
  };

  addGroup("videos",searching?"Videos":"Newest videos",
    normal,watchSearchVideoCard,"watch-search-video-grid");
  addGroup("shorts",searching?"Shorts":"Fresh Shorts",
    shorts,watchSearchVideoCard,"watch-search-video-grid");
  addGroup("live",searching?"Live now":"Live now · Trending",
    live,watchSearchLiveCard,"watch-search-live-grid");
  addGroup("music",searching?"Music":"New music",
    music,(track,index)=>watchSearchMusicCard(track,index),"watch-search-music-grid");
  addGroup("playlists",searching?"Playlists":"Popular public playlists",
    playlists,playlistCard,"watch-search-playlist-grid");

  const errorMessages = [];
  for(const key of ["videos","live","music","playlists"]){
    if(errors[key] && (watchSearchType==="all" || watchSearchType===key ||
       (key==="videos" && watchSearchType==="shorts"))){
      errorMessages.push(`${key}: ${errors[key]}`);
    }
  }

  if(errorMessages.length){
    sections.unshift(`<div class="note">${errorMessages.map(esc).join(" · ")}</div>`);
  }

  if(!total && !errorMessages.length){
    sections.push(`<div class="empty">${
      searching ? "No public results found. Try another search."
        : "No public content is available yet. Check back soon."
    }</div>`);
  }

  root.innerHTML = sections.join("");

  if(status){
    status.textContent = searching
      ? `${total.toLocaleString()} matching public result${total===1?"":"s"}`
      : `Newest and top-ranked public media · ${total.toLocaleString()} items`;
  }

  root.querySelectorAll("[data-watch-search-video]").forEach(button=>{
    button.addEventListener("click",()=>{
      const video = allVideos.find(item =>
        Number(item.id)===Number(button.dataset.watchSearchVideo)
      );
      if(video) openVideoPlayer(
        video,video.is_short===true || video.is_short==="true"
      );
    });
  });

  root.querySelectorAll("[data-watch-search-live]").forEach(button=>{
    button.addEventListener("click",()=>watchLiveBroadcast(
      button.dataset.watchSearchLive,button.dataset.watchSearchTitle
    ));
  });

  root.querySelectorAll("[data-watch-search-music]").forEach(button=>{
    button.addEventListener("click",()=>{
      startPlaylistVideoPlayback(music,Number(button.dataset.watchSearchMusic));
    });
  });

  wirePlaylistUI();
}

async function loadWatchDiscovery(){
  if(!isWatchDiscoveryPage() || watchSearchQuery.trim().length>=2) return;

  const root = $("#watchSearchResults");
  if(!root) return;

  const requestId = ++watchSearchRequestId;
  root.innerHTML='<div class="empty">Loading newest and top-ranked public media…</div>';
  const status = $("#watchSearchStatus");
  if(status) status.textContent="Loading public discovery…";

  const results = await Promise.allSettled([
    fetch(API_BASE+"/v1/videos",{credentials:"include",cache:"no-store"})
      .then(async response=>{
        const data = await response.json().catch(()=>[]);
        if(!response.ok) throw new Error(data.error||"Video discovery failed.");
        return Array.isArray(data) ? data : [];
      }),
    liveApi("/v1/live/discover?page=1&per_page=50&sort=trending"),
    musicApi("/v1/music/discover"),
    playlistApi("/v1/playlists")
  ]);

  if(requestId!==watchSearchRequestId || !isWatchDiscoveryPage() ||
     watchSearchQuery.trim().length>=2) return;

  watchDiscoveryResults = {videos:[],live:[],music:[],playlists:[]};
  watchDiscoveryErrors = {videos:"",live:"",music:"",playlists:""};

  if(results[0].status==="fulfilled"){
    watchDiscoveryResults.videos = results[0].value.filter(video =>
      video.status==="ready"
    );
  }else{
    watchDiscoveryErrors.videos = results[0].reason?.message||"Video discovery unavailable.";
  }

  if(results[1].status==="fulfilled"){
    watchDiscoveryResults.live = Array.isArray(results[1].value.items)
      ? results[1].value.items : [];
  }else{
    watchDiscoveryErrors.live = results[1].reason?.message||"Live discovery unavailable.";
  }

  if(results[2].status==="fulfilled"){
    watchDiscoveryResults.music = Array.isArray(results[2].value)
      ? results[2].value : [];
  }else{
    watchDiscoveryErrors.music = results[2].reason?.message||"Music discovery unavailable.";
  }

  if(results[3].status==="fulfilled"){
    watchDiscoveryResults.playlists = Array.isArray(results[3].value)
      ? results[3].value : [];
  }else{
    watchDiscoveryErrors.playlists = results[3].reason?.message||"Playlist discovery unavailable.";
  }

  renderWatchSearchResults();
}

async function loadWatchSearch(){
  const query = watchSearchQuery.trim();
  if(query.length<2){
    await loadWatchDiscovery();
    return;
  }

  if(!isWatchDiscoveryPage()) return;
  const root = $("#watchSearchResults");
  if(!root) return;

  const requestId = ++watchSearchRequestId;
  root.innerHTML='<div class="empty">Searching public media…</div>';
  const status = $("#watchSearchStatus");
  if(status) status.textContent="Searching all public content…";

  const liveParams = new URLSearchParams({
    q:query,page:"1",per_page:"50",sort:"trending"
  });

  const results = await Promise.allSettled([
    fetch(API_BASE+"/v1/videos/search?q="+encodeURIComponent(query),{
      credentials:"include",cache:"no-store"
    }).then(async response=>{
      const data = await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Video search failed.");
      return data;
    }),
    liveApi("/v1/live/discover?"+liveParams.toString()),
    musicApi("/v1/music/discover?q="+encodeURIComponent(query)),
    playlistApi("/v1/playlists?q="+encodeURIComponent(query))
  ]);

  if(requestId!==watchSearchRequestId || !isWatchDiscoveryPage() ||
     watchSearchQuery.trim().length<2) return;

  watchSearchResults = {videos:[],live:[],music:[],playlists:[]};
  watchSearchErrors = {videos:"",live:"",music:"",playlists:""};

  if(results[0].status==="fulfilled"){
    watchSearchResults.videos = Array.isArray(results[0].value)
      ? results[0].value : [];
  }else{
    watchSearchErrors.videos = results[0].reason?.message||"Video search unavailable.";
  }

  if(results[1].status==="fulfilled"){
    watchSearchResults.live = Array.isArray(results[1].value.items)
      ? results[1].value.items : [];
  }else{
    watchSearchErrors.live = results[1].reason?.message||"Live search unavailable.";
  }

  if(results[2].status==="fulfilled"){
    watchSearchResults.music = Array.isArray(results[2].value)
      ? results[2].value : [];
  }else{
    watchSearchErrors.music = results[2].reason?.message||"Music search unavailable.";
  }

  if(results[3].status==="fulfilled"){
    watchSearchResults.playlists = Array.isArray(results[3].value)
      ? results[3].value : [];
  }else{
    watchSearchErrors.playlists = results[3].reason?.message||"Playlist search unavailable.";
  }

  renderWatchSearchResults();
}

function wireWatchSearch(){
  const input = $("#watchSearchInput");
  if(!input) return;

  input.addEventListener("input",event=>{
    watchSearchQuery = event.currentTarget.value;
    watchSearchRequestId++;

    if(watchSearchTimer!==null) clearTimeout(watchSearchTimer);
    watchSearchTimer = null;

    if(watchSearchQuery.trim().length<2){
      watchSearchResults = {videos:[],live:[],music:[],playlists:[]};
      watchSearchErrors = {videos:"",live:"",music:"",playlists:""};
      renderWatchSearchResults();
      void loadWatchDiscovery();
      return;
    }

    const status = $("#watchSearchStatus");
    if(status) status.textContent="Searching all public content…";

    watchSearchTimer = setTimeout(()=>{
      watchSearchTimer = null;
      void loadWatchSearch();
    },350);
  });

  input.addEventListener("keydown",event=>{
    if(event.key==="Enter"){
      event.preventDefault();
      if(watchSearchTimer!==null) clearTimeout(watchSearchTimer);
      watchSearchTimer = null;
      void loadWatchSearch();
    }
  });

  $$("[data-watch-search-type]").forEach(button=>{
    button.addEventListener("click",()=>{
      watchSearchType = button.dataset.watchSearchType;
      $$("[data-watch-search-type]").forEach(filter=>{
        const active = filter.dataset.watchSearchType===watchSearchType;
        filter.classList.toggle("active",active);
        filter.setAttribute("aria-pressed",String(active));
      });
      renderWatchSearchResults();
    });
  });

  if(watchSearchQuery.trim().length>=2) void loadWatchSearch();
  else void loadWatchDiscovery();
}

function watchHub(){
  return `<div class="watch-hub">
    <div class="watch-section-content">${explore()}</div>
  </div>`;
}

function wireWatchSections(){
  const root = $("#watchSectionTabs");
  root?.querySelectorAll("[data-watch-section]").forEach(button=>{
    button.addEventListener("click",()=>go(button.dataset.watchSection));
  });
}

function boards(){return `${header("Your boards.","Save the good stuff. Organize it your way.",'<button class="primary" id="newBoard">＋ New board</button>')}<input class="search" id="boardSearch" placeholder="Search saved items…" style="width:100%;margin-bottom:15px"><div class="grid board-grid" id="boardGrid">${[["✦","Inspiration","12 saves"],["▤","Tutorials","8 saves"],["🍋","Recipes","5 saves"],["🎮","Game ideas","3 saves"]].map(x=>`<div class="board"><div class="board-art">${x[0]}</div><div><b>${x[1]}</b><small>${x[2]}</small></div></div>`).join("")}</div><h3 style="margin-top:28px">Saved posts</h3>${[...serverSavedPosts,...posts.filter(p=>!p._server&&saved.includes(p.id))].map(postCard).join("")||'<div class="empty">Your saved collection starts here.<br>Save a post from the feed to keep it.</div>'}`}
function communities(){return `${header("Communities.","Shared spaces, built around doing things.")}${[["🦀","Rustaceans","Code, systems, and crab appreciation","1.8k members","8 online"],["✳","Design Club","Make things clearer and kinder","920 members","3 online"],["🎮","Indie Arcade","Small games, big imagination","2.1k members","14 online"]].map(c=>`<div class="community"><div class="room-icon">${c[0]}</div><div><b>${c[1]}</b><small>${c[2]}<br>${c[3]} · ${c[4]}</small></div><button class="soft" data-join="${c[1]}">Open</button></div>`).join("")}<div class="panel-card"><b>Rustaceans · #lounge</b><p class="sub">Drop-in voice · 8 hanging out</p><div class="video-player" style="aspect-ratio:16/5;font-size:14px">▣　Screen share preview · Mira's terminal</div><button class="primary" id="joinVoice">Join voice room</button><h3>Text channels</h3><p class="sub"># general　　# guides　　# show-and-tell</p><h3>Forum · indexed Q&A</h3><p class="sub">How do you structure async workers? · 12 replies</p><p class="sub">Favorite Rust learning resources? · 28 replies</p></div>`}
function dms(){return `${header("Messages.","Direct conversations, without the noise.")}<div class="chat"><div class="chat-list">${["Mira Chen","Theo Park","Nadia Flores"].map((n,i)=>`<button class="chat-person ${activeChat===n?"active":""}" data-chat="${n}"><div class="avatar">${n[0]}</div>${n}</button>`).join("")}</div><div class="chat-body"><b>${activeChat}</b><div class="sub">End-to-end encryption is not enabled in this prototype.</div><div class="messages" id="messages">${messages.map((m,i)=>`<div class="bubble ${i%2?"mine":""}">${esc(m)}</div>`).join("")}</div><div class="send"><input id="messageInput" placeholder="Write a message…"><button class="primary" id="sendMessage">Send</button></div><div class="sub" style="margin-top:8px">＋ Attach file　　◉ Voice note (demo)</div></div></div>`}

// KATZ MUSIC WORKSPACE
let musicLoadVersion = 0;

let gamesCatalog = [];
let gamesLibrary = [];
let gamesMine = [];
let gamesSelected = null;
let gamesSelectedId = 0;
let gamesPlayingBuildId = 0;
let gamesActiveGameId = 0;
let gamesActiveSessionId = 0;
let gamesHeartbeatTimer = null;
let gamesRecentlyPlayed = [];
let gamesReviews = [];
let gamesReviewSummary = {average_rating:0, review_count:0};
let gamesReviewRating = 5;
let gamesReviewError = "";
let gamesReviewLoading = false;
let gamesBuilds = [];
let gamesSection = "store";
let gamesFilters = { q: "", genre: "", ai: "all", ai_features: "" };
let gamesLoading = false;
let gamesLoaded = false;
let gamesError = "";
let gamesRequestId = 0;
let gamesFriends = [];
let gamesInvitations = [];
let gamesSocialLoaded = false;
let gamesSocialLoading = false;
let gamesSocialError = "";
let gamesSocialPromise = null;
let gamesWishlist = [];
let gamesFriendsQuery = "";
let gamesAchievements = [];
let gamesAchievementsLoaded = false;
let gamesAchievementsLoading = false;
let gamesAchievementsError = "";
let gamesGameAchievements = [];
let gamesGameAchievementsLoading = false;
let gamesGameAchievementsError = "";
let gamesProgressionData = null;
let gamesProgressionKey = "";
let gamesProgressionLoadingKey = "";
let gamesProgressionError = "";
let gamesLeaderboardData = [];
let gamesLeaderboardLoaded = false;
let gamesLeaderboardLoading = false;
let gamesLeaderboardError = "";
let gamesSeasonData = null;
let gamesSeasonLeaderboard = null;
let gamesSeasonLoaded = false;
let gamesSeasonLoading = false;
let gamesSeasonError = "";
let gamesSeasonLeaderboardError = "";
let gamesSeasonArchive = [];
let gamesSeasonArchiveError = "";
let gamesSeasonArchiveData = null;
let gamesSeasonArchiveLoading = false;
let gamesSeasonArchiveDataError = "";
let gamesSeasonSelectedArchiveId = 0;
let gamesSeasonArchiveRequestId = 0;

const gameGenres = [
  "Action","Adventure","Arcade","Casual","Educational","Fighting",
  "Horror","Indie","MMO","Music","Platformer","Puzzle","Racing",
  "RPG","Simulation","Sports","Strategy","Other"
];

async function gamesApi(path, options={}) {
  const headers = {
    "Accept": "application/json",
    ...(options.headers || {})
  };

  const response = await fetch(API_BASE + path, {
    credentials: "include",
    cache: "no-store",
    ...options,
    headers
  });

  const data = await response.json().catch(() => ({}));

  if (!response.ok) {
    throw new Error(
      data.error || data.message || `Games request failed (${response.status}).`
    );
  }
  return data;
}


function formatGamePlaytime(seconds) {
  const total = Math.max(0, Number(seconds) || 0);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  if (hours > 0) return `${hours}h ${minutes}m`;
  if (minutes > 0) return `${minutes}m`;
  return `${Math.floor(total)}s`;
}

function formatGamePlayedDate(value) {
  if (!value) return "Recently";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "Recently" : date.toLocaleDateString();
}

function recentlyPlayedGameCard(game) {
  return `<div class="recent-played-card">
    ${gameCard(game)}
    <div class="recent-played-meta">
      <span>◷ ${formatGamePlaytime(game.total_play_seconds)}</span>
      <span>Last played ${esc(formatGamePlayedDate(game.last_played_at))}</span>
    </div>
  </div>`;
}

async function sendGamesHeartbeat() {
  const sessionId = gamesActiveSessionId;
  if (!sessionId) return;

  try {
    await gamesApi(`/v1/games/play-sessions/${sessionId}/heartbeat`, {
      method: "POST"
    });
  } catch (error) {
    console.warn("Game playtime heartbeat failed:", error);
  }
}

async function startGamePlaySession(gameId, buildId) {
  if (gamesActiveGameId || gamesActiveSessionId) {
    await stopGamePlaySession({keepPlayer: true, refresh: false});
  }

  let sessionId = 0;
  if (authUser) {
    try {
      const result = await gamesApi(`/v1/games/${Number(gameId)}/play-sessions`, {
        method: "POST",
        headers: {"Content-Type":"application/json"},
        body: JSON.stringify({build_id: Number(buildId)})
      });
      sessionId = Number(result.session_id) || 0;
    } catch (error) {
      console.warn("Could not start tracked game session:", error);
    }
  }

  gamesActiveGameId = Number(gameId);
  gamesActiveSessionId = sessionId;
  gamesPlayingBuildId = Number(buildId);

  if (gamesHeartbeatTimer) clearInterval(gamesHeartbeatTimer);
  gamesHeartbeatTimer = sessionId
    ? setInterval(sendGamesHeartbeat, 60000)
    : null;

  render();
}

async function stopGamePlaySession({keepPlayer = false, refresh = true} = {}) {
  const sessionId = gamesActiveSessionId;

  if (gamesHeartbeatTimer) {
    clearInterval(gamesHeartbeatTimer);
    gamesHeartbeatTimer = null;
  }

  gamesActiveSessionId = 0;
  gamesActiveGameId = 0;

  if (!keepPlayer) gamesPlayingBuildId = 0;

  if (sessionId) {
    try {
      await gamesApi(`/v1/games/play-sessions/${sessionId}/stop`, {
        method: "POST"
      });
    } catch (error) {
      console.warn("Could not close game play session:", error);
    }
  }

  if (authUser && sessionId) {
    await loadGamesProgression(true);
  }

  if (refresh && authUser) {
    gamesLoaded = false;
    await loadGamesData(true);
  } else if (tab === "Games") {
    render();
  }
}

function games() {
  return `${header(
    "Katz-box Games",
    "Discover independent games, support developers and build your library.",
    authUser
      ? '<button class="primary" data-games-create>＋ Publish a game</button>'
      : ""
  )}
  <div class="games-shell">
    <div class="games-tabs">
      <button data-games-section="store" class="${gamesSection==="store"?"active":""}">🎮 Store</button>
      <button data-games-section="seasons" class="${gamesSection==="seasons"?"active":""}">🏅 Seasons</button>
      <button data-games-section="leaderboard" class="${gamesSection==="leaderboard"?"active":""}">🏆 Leaderboard</button>
      <button data-games-section="library" class="${gamesSection==="library"?"active":""}">▣ My Library</button>
      ${authUser ? `<button data-games-section="wishlist" class="${gamesSection==="wishlist"?"active":""}">☆ Wishlist ${gamesWishlist.length ? `(${gamesWishlist.length})` : ""}</button>` : ""}
      ${authUser ? `<button data-games-section="achievements" class="${gamesSection==="achievements"?"active":""}">🏆 Achievements</button>` : ""}
      <button data-games-section="developer" class="${gamesSection==="developer"?"active":""}">🛠 Developer Studio</button>
      ${authUser ? `
        <button data-games-section="friends" class="${gamesSection==="friends"?"active":""}">♡ Friends</button>
        <button data-games-section="invites" class="${gamesSection==="invites"?"active":""}">✉ Invites</button>
      ` : ""}
    </div>
    <div id="gamesContent">${renderGamesContent()}</div>
  </div>`;
}

function gameAiLabel(game) {
  const labels = {
    none: "No AI-generated content declared",
    some: "Some AI-generated content",
    mostly: "Mostly AI-generated content",
    generated: "AI-generated content"
  };
  return labels[game.ai_content_level] || "AI disclosure unavailable";
}

function gameCard(game) {
  const developer = game.is_developer;
  const owned = game.is_owned;
  const action = developer
    ? "Manage game"
    : owned
      ? "In your library"
      : authUser
        ? "View / claim free"
        : "View game";

  return `<article class="game-card">
    <button class="game-card-main" data-game-open="${Number(game.id)}">
      <div class="game-card-art">🎮</div>
      <div class="game-card-info">
        <div class="game-card-title">${esc(game.title)}</div>
        <div class="sub">by ${esc(game.developer_name||game.developer_username)}</div>
        <p>${esc(game.summary||"An independent game on Katz-box.")}</p>
        <div class="game-tags">
          <span>${esc(game.genre)}</span>
          <span>${game.game_type==="browser"?"Browser":"Native"}</span>
          <span>${esc(gameAiLabel(game))}</span>
          ${game.ai_features?'<span>AI-powered features</span>':""}
        </div>
      </div>
    </button>
    <div class="game-card-footer">
      <span>${Number(game.owner_count||0).toLocaleString()} owners</span>
      ${authUser && (game.is_wishlisted || (!developer && !owned && game.status==="published" && game.visibility==="public"))
        ? `<button class="soft" type="button" data-game-wishlist-toggle="${Number(game.id)}" data-wishlisted="${game.is_wishlisted ? "true" : "false"}">${game.is_wishlisted ? "★ Wishlisted" : "＋ Wishlist"}</button>`
        : ""}
      <button class="soft" data-game-open="${Number(game.id)}">${action} →</button>
    </div>
  </article>`;
}


function renderGamesFriends() {
  const query = gamesFriendsQuery.trim().toLowerCase();
  const friends = gamesFriends.filter(friend =>
    !query ||
    friend.username.toLowerCase().includes(query) ||
    friend.display_name.toLowerCase().includes(query)
  );

  return `
    <div class="games-social-head">
      <div>
        <h2>Your friends</h2>
        <p class="sub">People who follow you. Pin favorites to keep them at the top.</p>
      </div>
      <span class="game-social-count">${gamesFriends.length} followers</span>
    </div>
    <form id="gamesFriendsFilter" class="games-filters">
      <input class="search" name="q" value="${esc(gamesFriendsQuery)}"
        placeholder="Search followers by name or username…">
      <button class="primary" type="submit">Search</button>
      <button class="soft" type="button" data-games-social-refresh>↻ Refresh</button>
    </form>
    ${gamesSocialError ? `<div class="note">${esc(gamesSocialError)}</div>` : ""}
    ${gamesSocialLoading && !gamesSocialLoaded
      ? '<div class="empty">Loading your friends…</div>'
      : friends.length
        ? `<div class="games-friends-list">${friends.map(friend => `
          <article class="game-friend-row">
            <div class="game-friend-avatar">${friend.avatar_url
              ? `<img src="${esc(friend.avatar_url)}" alt="" loading="lazy">`
              : esc((friend.display_name || friend.username).slice(0,1).toUpperCase())}</div>
            <div class="game-friend-info">
              <b>${esc(friend.display_name)}</b>
              <small>@${esc(friend.username)}</small>
              ${friend.is_pinned ? '<span class="game-pinned-label">★ Pinned favorite</span>' : ""}
            </div>
            <div class="game-friend-actions">
              <button class="soft" type="button" data-friend-profile="${esc(friend.username)}">Profile</button>
              <button class="soft" type="button"
                data-friend-${friend.is_pinned ? "unpin" : "pin"}="${Number(friend.user_id)}">
                ${friend.is_pinned ? "Unpin" : "★ Pin"}
              </button>
              <button class="primary" type="button"
                data-friend-invite="${Number(friend.user_id)}">Invite</button>
            </div>
          </article>`).join("")}</div>`
        : '<div class="empty">No followers match this search yet. When someone follows you, they will appear here automatically.</div>'}
  `;
}

function renderGameInvitationCard(invite) {
  const incoming = invite.direction === "incoming";
  const pending = invite.status === "pending";
  const person = incoming
    ? invite.inviter_display_name
    : invite.invitee_display_name;

  return `<article class="game-invitation-row">
    <div class="game-invitation-info">
      <b>${esc(invite.game_title)}</b>
      <small>${incoming ? "From" : "To"} ${esc(person || "Katz-box user")} · ${esc(invite.created_at || "")}</small>
      <span class="game-invitation-status ${esc(invite.status)}">${esc(invite.status)}</span>
    </div>
    <div class="game-friend-actions">
      ${incoming && pending ? `
        <button class="primary" type="button"
          data-game-invitation-respond="${Number(invite.id)}"
          data-response="accepted">Accept</button>
        <button class="soft" type="button"
          data-game-invitation-respond="${Number(invite.id)}"
          data-response="declined">Decline</button>
      ` : ""}
      ${!incoming && pending ? `
        <button class="soft" type="button"
          data-game-invitation-cancel="${Number(invite.id)}">Cancel invite</button>
      ` : ""}
      <button class="soft" type="button" data-game-open="${Number(invite.game_id)}">View game</button>
    </div>
  </article>`;
}

function renderGameInvitations() {
  const incoming = gamesInvitations.filter(i => i.direction === "incoming");
  const outgoing = gamesInvitations.filter(i => i.direction === "outgoing");

  return `
    <div class="games-social-head">
      <div>
        <h2>Game invitations</h2>
        <p class="sub">Invitations from followers and games you've shared.</p>
      </div>
      <button class="soft" type="button" data-games-social-refresh>↻ Refresh</button>
    </div>
    ${gamesSocialError ? `<div class="note">${esc(gamesSocialError)}</div>` : ""}
    <section class="games-panel">
      <h3>Incoming</h3>
      ${incoming.length
        ? `<div class="game-invitations-list">${incoming.map(renderGameInvitationCard).join("")}</div>`
        : '<p class="sub">No incoming invitations.</p>'}
    </section>
    <section class="games-panel">
      <h3>Sent by you</h3>
      ${outgoing.length
        ? `<div class="game-invitations-list">${outgoing.map(renderGameInvitationCard).join("")}</div>`
        : '<p class="sub">You have not sent any invitations yet.</p>'}
    </section>
  `;
}



async function loadGamesLeaderboard(force = false) {
  if (gamesLeaderboardLoading) return;
  if (!force && gamesLeaderboardLoaded) return;

  gamesLeaderboardLoading = true;
  gamesLeaderboardError = "";

  try {
    const result = await gamesApi("/v1/games/leaderboard");
    gamesLeaderboardData = Array.isArray(result) ? result : [];
    gamesLeaderboardLoaded = true;
  } catch (error) {
    gamesLeaderboardError = error.message || "Could not load the leaderboard.";
  } finally {
    gamesLeaderboardLoading = false;
    if (tab === "Games" && gamesSection === "leaderboard") render();
  }
}

function renderGamesLeaderboard() {
  if (gamesLeaderboardLoading) {
    return '<div class="empty">Loading gamer rankings…</div>';
  }

  if (gamesLeaderboardError) {
    return `<div class="empty">
      ${esc(gamesLeaderboardError)}
      <button class="soft" type="button" data-games-leaderboard-retry>Retry</button>
    </div>`;
  }

  if (!gamesLeaderboardData.length) {
    return `<section class="games-panel">
      <h2>Gamer Leaderboard</h2>
      <p class="sub">No public gamer profiles are ranked yet. Make your Gaming Activity public to appear here.</p>
    </section>`;
  }

  return `<section class="games-leaderboard">
    <div class="games-social-head">
      <div>
        <h2>Gamer Leaderboard</h2>
        <p class="sub">Top players ranked by Gamer XP. Only public gaming profiles appear.</p>
      </div>
      <button class="soft" type="button" data-games-leaderboard-retry>↻ Refresh</button>
    </div>
    <div class="games-leaderboard-list">
      ${gamesLeaderboardData.map(player => {
        const rank = Number(player.rank) || 0;
        const own = authUser &&
          authUser.username.toLowerCase() === String(player.username).toLowerCase();

        return `<article class="games-leaderboard-row ${own ? "is-you" : ""}">
          <div class="games-leaderboard-rank">${rank <= 3 ? ["🥇", "🥈", "🥉"][rank - 1] : `#${rank}`}</div>
          <div class="games-leaderboard-player">
            <b>${esc(player.display_name || player.username)} ${own ? '<span class="game-social-count">You</span>' : ""}</b>
            <small>@${esc(player.username)}</small>
            <div class="games-leaderboard-stats">
              <span>🎮 ${Number(player.games_played) || 0} played</span>
              <span>▣ ${Number(player.owned_games) || 0} owned</span>
              <span>◷ ${Number(player.played_hours) || 0} hours</span>
              <span>✓ ${Number(player.completed_games) || 0} completed</span>
              <span>🏅 ${Number(player.seasonal_xp) || 0} seasonal XP</span>
            </div>
          </div>
          <div class="games-leaderboard-level">
            <b>Level ${Number(player.level) || 1}</b>
            <span>${Number(player.total_xp || 0).toLocaleString()} XP</span>
            <div class="gamer-level-progress">
              <span style="width:${Math.max(0, Math.min(100, Number(player.progress_percent) || 0))}%"></span>
            </div>
          </div>
          <button class="soft" type="button"
            data-gamer-leaderboard-profile="${esc(player.username)}">Profile →</button>
        </article>`;
      }).join("")}
    </div>
  </section>`;
}



async function loadGamesSeasonArchive(seasonId) {
  const id = Number(seasonId);
  if (!Number.isSafeInteger(id) || id <= 0) return;

  const requestId = ++gamesSeasonArchiveRequestId;
  gamesSeasonArchiveLoading = true;
  gamesSeasonArchiveDataError = "";
  gamesSeasonArchiveData = null;

  try {
    const result = await gamesApi(`/v1/games/seasons/archive/${id}`);
    if (requestId !== gamesSeasonArchiveRequestId) return;
    if (gamesSeasonSelectedArchiveId !== id) return;
    gamesSeasonArchiveData = result;
  } catch (error) {
    if (requestId === gamesSeasonArchiveRequestId) {
      gamesSeasonArchiveDataError = error.message || "Could not load archived season rankings.";
    }
  } finally {
    if (requestId === gamesSeasonArchiveRequestId) {
      gamesSeasonArchiveLoading = false;
      if (tab === "Games" && gamesSection === "seasons") render();
    }
  }
}

async function loadGamesSeason(force = false) {
  if (gamesSeasonLoading) return;
  if (!force && gamesSeasonLoaded) return;

  gamesSeasonLoading = true;
  gamesSeasonError = "";
  gamesSeasonLeaderboardError = "";
  gamesSeasonArchiveError = "";

  try {
    const [currentResult, leaderboardResult, archiveResult] = await Promise.allSettled([
      gamesApi("/v1/games/seasons/current"),
      gamesApi("/v1/games/seasons/leaderboard"),
      gamesApi("/v1/games/seasons/archive")
    ]);

    if (currentResult.status === "fulfilled") {
      gamesSeasonData = currentResult.value;
    } else {
      gamesSeasonData = null;
      gamesSeasonError = currentResult.reason?.message || "Could not load seasonal badges.";
    }

    if (leaderboardResult.status === "fulfilled") {
      gamesSeasonLeaderboard = leaderboardResult.value;
    } else {
      gamesSeasonLeaderboard = null;
      gamesSeasonLeaderboardError = leaderboardResult.reason?.message || "Could not load seasonal rankings.";
    }

    if (archiveResult.status === "fulfilled") {
      gamesSeasonArchive = Array.isArray(archiveResult.value?.seasons)
        ? archiveResult.value.seasons : [];
    } else {
      gamesSeasonArchive = [];
      gamesSeasonArchiveError = archiveResult.reason?.message || "Could not load season archive.";
    }

    const selectedExists = gamesSeasonArchive.some(
      season => Number(season.id) === gamesSeasonSelectedArchiveId
    );

    if (gamesSeasonSelectedArchiveId && !selectedExists) {
      gamesSeasonSelectedArchiveId = 0;
      gamesSeasonArchiveData = null;
    }

    const hasCurrentSeason = !!gamesSeasonData?.season || !!gamesSeasonLeaderboard?.season;

    if (!hasCurrentSeason && !gamesSeasonSelectedArchiveId && gamesSeasonArchive.length) {
      gamesSeasonSelectedArchiveId = Number(gamesSeasonArchive[0].id);
    }

    gamesSeasonLoaded = true;

    if (gamesSeasonSelectedArchiveId) {
      await loadGamesSeasonArchive(gamesSeasonSelectedArchiveId);
    }
  } finally {
    gamesSeasonLoading = false;
    if (tab === "Games" && gamesSection === "seasons") render();
  }
}

function renderSeasonArchiveSelector(currentSeason) {
  return `<div class="games-season-archive-selector">
    <label for="gamesSeasonArchiveSelect">Season</label>
    <select class="search" id="gamesSeasonArchiveSelect">
      <option value="current" ${gamesSeasonSelectedArchiveId ? "" : "selected"}>
        ${esc(currentSeason?.name || "Current season")}
      </option>
      ${gamesSeasonArchive.map(season => `
        <option value="${Number(season.id)}"
          ${gamesSeasonSelectedArchiveId === Number(season.id) ? "selected" : ""}>
          ${esc(season.name)} · Final results
        </option>
      `).join("")}
    </select>
    ${gamesSeasonArchiveError
      ? `<small class="note">${esc(gamesSeasonArchiveError)}</small>`
      : ""}
  </div>`;
}


function renderGamesSeason() {
  if (gamesSeasonLoading && !gamesSeasonLoaded) {
    return '<div class="empty">Loading seasonal badges and rankings…</div>';
  }

  const currentSeason = gamesSeasonData?.season || gamesSeasonLeaderboard?.season;
  const selector = renderSeasonArchiveSelector(currentSeason);

  if (gamesSeasonSelectedArchiveId) {
    if (gamesSeasonArchiveLoading) {
      return `${selector}<div class="empty">Loading final season results…</div>`;
    }

    if (gamesSeasonArchiveDataError) {
      return `${selector}<div class="empty">
        ${esc(gamesSeasonArchiveDataError)}
        <button class="soft" type="button" data-games-season-archive-retry>Retry</button>
      </div>`;
    }

    const archivedSeason = gamesSeasonArchiveData?.season;
    if (!archivedSeason) {
      return `${selector}<div class="empty">Archived season results are not available.</div>`;
    }

    const entries = Array.isArray(gamesSeasonArchiveData?.entries)
      ? gamesSeasonArchiveData.entries : [];

    const podium = entries.slice(0, 3);
    const podiumMarkup = podium.length
      ? `<div class="games-season-podium">
          ${podium.map(player => {
            const rank = Number(player.rank) || 0;
            const privatePlayer = !player.username;
            const name = privatePlayer
              ? "Private player"
              : (player.display_name || player.username);
            const medals = {1: "🥇", 2: "🥈", 3: "🥉"};

            return `<article class="games-season-podium-card rank-${rank}">
              <span class="games-season-podium-medal">${medals[rank] || "🏅"}</span>
              <span class="games-season-podium-rank">#${rank}</span>
              <b>${esc(name)}</b>
              <strong>${Number(player.season_points || 0).toLocaleString()} points</strong>
              <small>${Number(player.badges_earned) || 0} badges earned</small>
              ${!privatePlayer
                ? `<button class="soft" type="button"
                    data-season-player-profile="${esc(player.username)}">View profile</button>`
                : '<small>Profile private</small>'}
            </article>`;
          }).join("")}
        </div>`
      : '<p class="sub">No public players were ranked in this season.</p>';

    const archivedRows = entries.length
      ? `<div class="games-leaderboard-list">
          ${entries.map(player => {
            const privatePlayer = !player.username;
            const name = privatePlayer
              ? "Private player"
              : (player.display_name || player.username);

            return `<article class="games-leaderboard-row">
              <div class="games-leaderboard-rank">#${Number(player.rank) || 0}</div>
              <div class="games-leaderboard-player">
                <b>${esc(name)}</b>
                ${!privatePlayer ? `<small>@${esc(player.username)}</small>` : ""}
                <div class="games-leaderboard-stats">
                  <span>🏅 ${Number(player.badges_earned) || 0} badges</span>
                  <span>🎮 ${Number(player.unique_games) || 0} games</span>
                  <span>◷ ${Number(player.played_hours) || 0} hours</span>
                  <span>✓ ${Number(player.completed_games) || 0} completed</span>
                </div>
              </div>
              <div class="games-leaderboard-level">
                <b>${Number(player.season_points || 0).toLocaleString()} points</b>
                <span>${Number(player.badge_points) || 0} badge bonus</span>
              </div>
              ${!privatePlayer
                ? `<button class="soft" type="button"
                    data-season-player-profile="${esc(player.username)}">Profile →</button>`
                : ""}
            </article>`;
          }).join("")}
        </div>`
      : '<p class="sub">This season has no saved ranking entries.</p>';

    return `<section class="games-season-page">
      ${selector}
      <div class="games-season-header">
        <div>
          <span class="games-season-kicker">FINAL SEASON RESULTS</span>
          <h2>${esc(archivedSeason.name)}</h2>
          <p class="sub">${esc(formatGamePlayedDate(archivedSeason.starts_at))} – ${esc(formatGamePlayedDate(archivedSeason.ends_at))}</p>
          <p class="sub">These standings are saved and do not change after the season ends.</p>
        </div>
        <span class="game-social-count">Finalized</span>
      </div>
      <section class="games-panel">
        <h3>Season podium</h3>
        ${podiumMarkup}
      </section>
      <section class="games-panel">
        <h3>Final leaderboard</h3>
        ${archivedRows}
      </section>
    </section>`;
  }

  const season = currentSeason;

  if (!season) {
    return `${selector}<section class="games-panel">
      <h2>Seasonal gaming</h2>
      <p class="sub">${esc(gamesSeasonError || gamesSeasonLeaderboardError || "There is currently no active gaming season.")}</p>
      ${gamesSeasonArchiveError
        ? `<p class="note">${esc(gamesSeasonArchiveError)}</p>`
        : ""}
      <button class="soft" type="button" data-games-season-refresh>Retry</button>
    </section>`;
  }

  const badges = Array.isArray(gamesSeasonData?.badges)
    ? gamesSeasonData.badges : [];
  const earned = Array.isArray(gamesSeasonData?.earned_badges)
    ? gamesSeasonData.earned_badges : [];
  const entries = Array.isArray(gamesSeasonLeaderboard?.entries)
    ? gamesSeasonLeaderboard.entries : [];

  const metricLabels = {
    unique_games: "Different games played",
    play_hours: "Tracked play hours",
    completed_games: "Games completed",
    achievements: "Achievements earned",
    owned_games: "Eligible games acquired"
  };

  const badgeCards = badges.length
    ? `<div class="games-season-badge-grid">
        ${badges.map(badge => {
          const value = Math.max(0, Number(badge.current_value) || 0);
          const target = Math.max(1, Number(badge.threshold_value) || 1);
          const percent = Math.max(0, Math.min(100, value / target * 100));
          const unlocked = !!badge.unlocked_at;

          return `<article class="games-season-badge ${unlocked ? "unlocked" : "locked"}">
            <div class="games-season-badge-top">
              <span class="games-season-badge-icon">${esc(badge.icon)}</span>
              <span class="games-season-badge-status">${unlocked ? "✓ Earned" : "In progress"}</span>
            </div>
            <b>${esc(badge.title)}</b>
            <p>${esc(badge.description)}</p>
            <div class="games-season-progress">
              <span style="width:${percent}%"></span>
            </div>
            <small>${value.toLocaleString()} / ${target.toLocaleString()} ${esc(metricLabels[badge.metric] || badge.metric)}</small>
            <small>Season reward: ${Number(badge.reward_points) || 0} points</small>
            ${unlocked
              ? `<small class="games-season-unlocked">Unlocked ${esc(formatGamePlayedDate(badge.unlocked_at))}</small>`
              : ""}
          </article>`;
        }).join("")}
      </div>`
    : '<p class="sub">No seasonal badges are configured yet.</p>';

  const earnedCards = earned.length
    ? `<div class="games-season-collection">
        ${earned.map(badge => `
          <article class="games-season-earned-card">
            <span>${esc(badge.icon)}</span>
            <div>
              <b>${esc(badge.title)}</b>
              <small>${esc(badge.season_name)} · ${Number(badge.reward_points) || 0} points</small>
            </div>
          </article>
        `).join("")}
      </div>`
    : `<p class="sub">${authUser
      ? "Your seasonal badge collection starts here. Earn badges by playing during this season."
      : "Sign in to keep a permanent collection of your earned seasonal badges."}</p>`;

  const ranking = entries.length
    ? `<div class="games-leaderboard-list">
        ${entries.map(player => {
          const rank = Number(player.rank) || 0;
          const own = authUser &&
            authUser.username.toLowerCase() === String(player.username).toLowerCase();

          return `<article class="games-leaderboard-row ${own ? "is-you" : ""}">
            <div class="games-leaderboard-rank">${rank <= 3 ? ["🥇", "🥈", "🥉"][rank - 1] : `#${rank}`}</div>
            <div class="games-leaderboard-player">
              <b>${esc(player.display_name || player.username)} ${own ? '<span class="game-social-count">You</span>' : ""}</b>
              <small>@${esc(player.username)}</small>
              <div class="games-leaderboard-stats">
                <span>🏅 ${Number(player.badges_earned) || 0} badges</span>
                <span>🎮 ${Number(player.unique_games) || 0} games</span>
                <span>◷ ${Number(player.played_hours) || 0} hours</span>
                <span>✓ ${Number(player.completed_games) || 0} completed</span>
              </div>
            </div>
            <div class="games-leaderboard-level">
              <b>${Number(player.season_points) || 0} points</b>
              <span>${Number(player.badge_points) || 0} badge bonus</span>
            </div>
            <button class="soft" type="button"
              data-season-player-profile="${esc(player.username)}">Profile →</button>
          </article>`;
        }).join("")}
      </div>`
    : '<p class="sub">No seasonal rankings yet. Be among the first to earn points!</p>';

  return `<section class="games-season-page">
    ${selector}
    <div class="games-season-header">
      <div>
        <span class="games-season-kicker">LIMITED-TIME BADGES</span>
        <h2>${esc(season.name)}</h2>
        <p class="sub">${esc(formatGamePlayedDate(season.starts_at))} – ${esc(formatGamePlayedDate(season.ends_at))}</p>
        <p class="sub">Earn seasonal badges and compete for a place in the seasonal ranking. Your lifetime Gamer Level is unchanged.</p>
      </div>
      <button class="soft" type="button" data-games-season-refresh>↻ Refresh</button>
    </div>

    ${gamesSeasonError
      ? `<div class="note">${esc(gamesSeasonError)}</div>`
      : ""}
    <section class="games-panel">
      <div class="games-social-head">
        <div>
          <h3>Seasonal badges</h3>
          <p class="sub">Progress is based on activity recorded during this season.</p>
        </div>
        <span class="game-social-count">${badges.filter(b => b.unlocked_at).length} / ${badges.length} earned</span>
      </div>
      ${badgeCards}
    </section>

    <section class="games-panel">
      <h3>Your seasonal badge collection</h3>
      <p class="sub">Badges from completed seasons stay in your collection.</p>
      ${earnedCards}
    </section>

    <section class="games-panel">
      <div class="games-social-head">
        <div>
          <h3>${esc(season.name)} ranking</h3>
          <p class="sub">Season points are separate from lifetime Gamer XP. Public gaming profiles only.</p>
        </div>
      </div>
      ${gamesSeasonLeaderboardError
        ? `<div class="note">${esc(gamesSeasonLeaderboardError)}
            <button class="soft" type="button" data-games-season-refresh>Retry</button>
          </div>`
        : ranking}
    </section>
  </section>`;
}

function renderGamerProgression(progress, compact = false) {
  if (!progress) {
    const key = authUser?.username?.toLowerCase() || "";
    const loading = key && gamesProgressionLoadingKey === key;

    return `<section class="gamer-level-card">
      <p class="sub">${loading ? "Loading your gamer level…" : esc(gamesProgressionError || "Gamer level unavailable.")}</p>
      ${!loading && gamesProgressionError
        ? '<button class="soft" type="button" data-games-progression-retry>Retry</button>'
        : ""}
    </section>`;
  }

  const level = Math.max(1, Number(progress.level) || 1);
  const totalXp = Math.max(0, Number(progress.total_xp) || 0);
  const currentXp = Math.max(0, Number(progress.level_xp) || 0);
  const requiredXp = Math.max(0, Number(progress.level_xp_required) || 0);
  const percent = Math.max(0, Math.min(100, Number(progress.progress_percent) || 0));

  return `<section class="gamer-level-card ${compact ? "compact" : ""}">
    <div class="gamer-level-heading">
      <div class="gamer-level-emblem">
        <span>GAMER</span>
        <b>${level}</b>
      </div>
      <div class="gamer-level-main">
        <h3>Gamer Level ${level}</h3>
        <p class="sub">${totalXp.toLocaleString()} total XP · ${currentXp.toLocaleString()} / ${requiredXp.toLocaleString()} XP to next level</p>
        <div class="gamer-level-progress">
          <span style="width:${percent}%"></span>
        </div>
        <small>${percent}% to Level ${level + 1}</small>
      </div>
    </div>
    <div class="gamer-level-stats">
      <div><b>${Number(progress.owned_games) || 0}</b><span>Owned games</span></div>
      <div><b>${Number(progress.played_hours) || 0}</b><span>Play hours</span></div>
      <div><b>${Number(progress.completed_games) || 0}</b><span>Completed</span></div>
      <div><b>${Number(progress.achievements_earned) || 0}</b><span>Achievements</span></div>
      <div><b>${Number(progress.games_played) || 0}</b><span>Games played</span></div>
      <div><b>${Number(progress.seasonal_xp) || 0}</b><span>Seasonal XP</span></div>
    </div>
  </section>`;
}

async function loadGamesProgression(force = false) {
  const key = authUser?.username?.toLowerCase() || "";
  if (!key) return;
  if (!force && gamesProgressionKey === key) return;
  if (gamesProgressionLoadingKey === key) return;

  gamesProgressionLoadingKey = key;
  gamesProgressionError = "";

  try {
    const result = await gamesApi("/v1/games/progression");
    if (authUser?.username?.toLowerCase() !== key) return;

    gamesProgressionData = result;
    gamesProgressionKey = key;
  } catch (error) {
    if (authUser?.username?.toLowerCase() === key) {
      gamesProgressionData = null;
      gamesProgressionKey = key;
      gamesProgressionError = error.message;
    }
  } finally {
    if (gamesProgressionLoadingKey === key) {
      gamesProgressionLoadingKey = "";
      if (tab === "Games" && gamesSection === "library") render();
    }
  }
}

function renderGamesContent() {
  if (gamesSelectedId) {
    if (!gamesSelected) {
      return '<div class="empty">Loading game details…</div>';
    }
    return renderGameDetails();
  }

  if (gamesSection==="store") {
    const filters = `<form id="gamesFilterForm" class="games-filters">
      <input class="search" name="q" maxlength="120"
        value="${esc(gamesFilters.q)}" placeholder="Search games…">
      <select class="search" name="genre">
        <option value="">All genres</option>
        ${gameGenres.map(g=>`<option value="${esc(g)}" ${gamesFilters.genre===g?"selected":""}>${esc(g)}</option>`).join("")}
      </select>
      <select class="search" name="ai">
        <option value="all" ${gamesFilters.ai==="all"?"selected":""}>All AI labels</option>
        <option value="none" ${gamesFilters.ai==="none"?"selected":""}>No AI-generated content</option>
        <option value="any" ${gamesFilters.ai==="any"?"selected":""}>Any AI-generated content</option>
        <option value="some" ${gamesFilters.ai==="some"?"selected":""}>Some AI-generated content</option>
        <option value="mostly" ${gamesFilters.ai==="mostly"?"selected":""}>Mostly AI-generated</option>
        <option value="generated" ${gamesFilters.ai==="generated"?"selected":""}>AI-generated</option>
      </select>
      <select class="search" name="ai_features">
        <option value="">AI features: any</option>
        <option value="true" ${gamesFilters.ai_features==="true"?"selected":""}>Has AI-powered features</option>
        <option value="false" ${gamesFilters.ai_features==="false"?"selected":""}>No AI-powered features</option>
      </select>
      <button class="primary" type="submit">Search</button>
    </form>`;

    const list = gamesCatalog;
    return `${filters}
      ${gamesLoading && !gamesLoaded ? '<div class="empty">Loading games…</div>' : ""}
      ${gamesError ? `<div class="empty">${esc(gamesError)} <button class="soft" data-games-retry>Retry</button></div>` : ""}
      ${list.length
        ? `<div class="games-grid">${list.map(gameCard).join("")}</div>`
        : !gamesLoading && !gamesError
          ? '<div class="empty">No games match these filters yet. Try another search or publish the first game.</div>'
          : ""}`;
  }

  if (gamesSection === "leaderboard") {
    if (!gamesLeaderboardLoaded && !gamesLeaderboardLoading && !gamesLeaderboardError) loadGamesLeaderboard();
    return renderGamesLeaderboard();
  }

  if (gamesSection === "seasons") {
    if (!gamesSeasonLoaded && !gamesSeasonLoading) loadGamesSeason();
    return renderGamesSeason();
  }

  if (!authUser) {
    return '<div class="empty">Sign in to see your library and publish games.<br><button class="primary" id="gamesSignIn">Sign in</button></div>';
  }

  if (gamesSection==="friends") return renderGamesFriends();
  if (gamesSection==="invites") return renderGameInvitations();
  if (gamesSection==="achievements") return renderGamesAchievements();

  if (gamesSection==="wishlist") {
    return `<div class="games-social-head">
        <div>
          <h2>Your wishlist</h2>
          <p class="sub">Games you want to keep an eye on.</p>
        </div>
        <span class="game-social-count">${gamesWishlist.length} saved</span>
      </div>
      ${gamesWishlist.length
        ? `<div class="games-grid">${gamesWishlist.map(gameCard).join("")}</div>`
        : '<div class="empty">Your wishlist is empty. Browse the Store and save games you want to play later.</div>'}`;
  }

  if (gamesSection==="library") {
    if (authUser) loadGamesProgression();

    return `${renderGamerProgression(gamesProgressionKey === authUser?.username?.toLowerCase()
        ? gamesProgressionData : null)}
      <section class="games-recent-section">
        <h2>Recently Played</h2>
        ${gamesRecentlyPlayed.length
          ? `<div class="games-grid">${gamesRecentlyPlayed.map(recentlyPlayedGameCard).join("")}</div>`
          : '<p class="sub">Games you play will appear here with your playtime.</p>'}
      </section>
      <h2>Your games</h2>
      ${gamesLibrary.length
        ? `<div class="games-grid">${gamesLibrary.map(gameCard).join("")}</div>`
        : '<div class="empty">Your library is empty. Visit the Store to claim free games.</div>'}`;
  }

  return `<div class="games-studio-head">
      <div><h2>Developer Studio</h2><p class="sub">Publish a game under your own profile.</p></div>
      <button class="primary" data-games-create>＋ Create game</button>
    </div>
    ${gamesMine.length
      ? `<div class="games-grid">${gamesMine.map(gameCard).join("")}</div>`
      : '<div class="empty">You have not published a game page yet. Create one to get started.</div>'}`;
}

function gamePlatformLabel(platform) {
  const labels = {
    windows:"Windows", linux:"Linux", macos:"macOS",
    web:"Web", android:"Android", ios:"iOS"
  };
  return labels[platform] || String(platform || "Unknown");
}


async function refreshGameReviews(gameId=gamesSelectedId) {
  gamesReviewLoading = true;
  gamesReviewError = "";

  try {
    const result = await gamesApi(`/v1/games/${Number(gameId)}/reviews`);
    if (Number(gameId) !== gamesSelectedId) return;

    gamesReviews = Array.isArray(result.reviews) ? result.reviews : [];
    gamesReviewSummary = {
      average_rating: Number(result.average_rating) || 0,
      review_count: Number(result.review_count) || 0
    };

    const mine = gamesReviews.find(review => review.is_mine);
    if (mine) gamesReviewRating = Number(mine.rating) || 5;
  } catch (error) {
    gamesReviewError = error.message;
  } finally {
    gamesReviewLoading = false;
  }
}

function renderGameReviews(game, developer, owned) {
  if (game.status !== "published" || game.visibility === "private") return "";

  const average = Number(gamesReviewSummary.average_rating) || 0;
  const count = Number(gamesReviewSummary.review_count) || 0;
  const ownReview = gamesReviews.find(review => review.is_mine);
  const canReview = !!authUser && owned && !developer;
  const canClaim = !!authUser && !owned && !developer &&
    game.status === "published" && game.visibility === "public";
  const selectedRating = Math.max(1, Math.min(5, Number(gamesReviewRating) || 5));

  const reviewForm = canReview ? `
    <form id="gameReviewForm" class="games-form game-review-form">
      <h3>${ownReview ? "Update your review" : "Write a review"}</h3>
      <label>Your rating</label>
      <div class="game-review-stars" role="group" aria-label="Choose a rating">
        ${Array.from({length:5}, (_,index) => {
          const rating = index + 1;
          return `<button type="button"
            class="${rating <= selectedRating ? "selected" : ""}"
            data-review-rating="${rating}"
            aria-pressed="${rating === selectedRating}"
            title="${rating} star${rating === 1 ? "" : "s"}">★</button>`;
        }).join("")}
      </div>
      <input type="hidden" id="gameReviewRating" name="rating" value="${selectedRating}">
      <label for="gameReviewBody">Your experience</label>
      <textarea class="search" id="gameReviewBody" name="body"
        maxlength="3000" rows="4" required
        placeholder="What did you enjoy? How does the game play?">${esc(ownReview?.body || "")}</textarea>
      <div class="game-review-form-actions">
        <button class="primary" type="submit">${ownReview ? "Save changes" : "Post review"}</button>
        ${ownReview ? `<button class="soft game-danger-button" type="button" data-game-review-delete="${Number(game.id)}">Delete my review</button>` : ""}
      </div>
      <p class="sub">Only verified owners can review a game. You can edit or remove your review later.</p>
    </form>
  ` : developer
      ? '<div class="game-review-access-note"><b>Developer account</b><p class="sub">You published this game, so you cannot review your own game. Reviews are reserved for players.</p></div>'
      : canClaim
        ? `<div class="game-review-access-note">
            <b>Own this game to review it</b>
            <p class="sub">Add this free game to your library. The interactive star selector and review form will then appear here.</p>
            <button class="primary" type="button" data-game-claim>＋ Add free to library</button>
          </div>`
        : authUser
          ? '<div class="game-review-access-note"><b>Verified owners only</b><p class="sub">You need to own this game before you can leave a review. This title is not currently available for free claiming.</p></div>'
          : '<div class="game-review-access-note"><b>Sign in to review</b><p class="sub">Reviews are reserved for verified game owners.</p><button class="primary" type="button" id="gameReviewSignIn">Sign in</button></div>';

  const reviewList = gamesReviews.length
    ? `<div class="game-reviews-list">
        ${gamesReviews.map(review => `
          <article class="game-review-row">
            <div class="game-review-heading">
              <div>
                <b>${esc(review.display_name)}</b>
                <small>@${esc(review.username)}</small>
              </div>
              ${review.is_mine ? '<span class="game-pinned-label">Your review</span>' : ""}
            </div>
            <div class="game-review-rating" aria-label="${Number(review.rating)} out of 5 stars">
              ${"★".repeat(Number(review.rating))}${"☆".repeat(5 - Number(review.rating))}
            </div>
            <p class="game-review-body">${esc(review.body)}</p>
            <small class="game-review-date">Updated ${esc(formatGamePlayedDate(review.updated_at))}</small>
          </article>
        `).join("")}
      </div>`
    : '<p class="sub">No written reviews yet. Be the first owner to share your experience.</p>';

  return `<section class="games-panel game-reviews-panel">
    <div class="game-reviews-summary">
      <div>
        <h2>Player reviews</h2>
        <p class="sub">${count} review${count === 1 ? "" : "s"}</p>
      </div>
      <div class="game-reviews-average">
        <strong>${average ? average.toFixed(1) : "—"}</strong>
        <span>${"★".repeat(Math.round(average))}${"☆".repeat(5 - Math.round(average))}</span>
      </div>
    </div>
    ${gamesReviewLoading ? '<p class="sub">Loading reviews…</p>' : ""}
    ${gamesReviewError ? `<p class="note">${esc(gamesReviewError)}</p>` : reviewList}
    ${reviewForm}
  </section>`;
}


async function loadGamesAchievements(force=false) {
  if (!authUser || gamesAchievementsLoading ||
      (gamesAchievementsLoaded && !force)) return;

  gamesAchievementsLoading = true;
  gamesAchievementsError = "";

  try {
    const result = await gamesApi("/v1/games/achievements");
    gamesAchievements = Array.isArray(result) ? result : [];
    gamesAchievementsLoaded = true;
  } catch (error) {
    gamesAchievementsError = error.message;
  } finally {
    gamesAchievementsLoading = false;
    if (tab === "Games" && gamesSection === "achievements") render();
  }
}

async function loadSelectedGameAchievements(gameId) {
  gamesGameAchievements = [];
  gamesGameAchievementsError = "";
  gamesGameAchievementsLoading = true;

  try {
    const result = await gamesApi(`/v1/games/${Number(gameId)}/achievements`);
    if (gamesSelectedId !== Number(gameId)) return;
    gamesGameAchievements = Array.isArray(result) ? result : [];
  } catch (error) {
    if (gamesSelectedId === Number(gameId)) {
      gamesGameAchievementsError = error.message;
    }
  } finally {
    if (gamesSelectedId === Number(gameId)) {
      gamesGameAchievementsLoading = false;
      if (tab === "Games") render();
    }
  }
}

function achievementProgressCard(achievement) {
  const current = Math.max(0, Number(achievement.current_value) || 0);
  const target = Math.max(1, Number(achievement.threshold_value) || 1);
  const percent = Math.min(100, Math.round(current / target * 100));
  const unlocked = !!achievement.unlocked_at;
  const formatValue = value => achievement.metric === "total_seconds"
    ? formatGamePlaytime(value)
    : Number(value).toLocaleString();

  return `<article class="game-achievement-card ${unlocked ? "unlocked" : "locked"}">
    <div class="game-achievement-icon">${esc(achievement.icon)}</div>
    <div class="game-achievement-info">
      <div class="game-achievement-title">
        <b>${esc(achievement.title)}</b>
        ${unlocked ? '<span class="game-achievement-earned">✓ Earned</span>' : '<span class="game-achievement-locked">Locked</span>'}
      </div>
      <p>${esc(achievement.description)}</p>
      <div class="game-achievement-progress">
        <div style="width:${unlocked ? 100 : percent}%"></div>
      </div>
      <small>${unlocked
        ? `Unlocked ${esc(formatGamePlayedDate(achievement.unlocked_at))}`
        : `${formatValue(current)} / ${formatValue(target)}`}</small>
    </div>
  </article>`;
}

function renderGamesAchievements() {
  const unlocked = gamesAchievements.filter(a => a.unlocked_at).length;

  if (gamesAchievementsLoading) {
    return '<div class="empty">Loading your achievements…</div>';
  }

  if (gamesAchievementsError) {
    return `<div class="empty">${esc(gamesAchievementsError)}
      <button class="soft" type="button" data-games-achievements-retry>Retry</button>
    </div>`;
  }

  return `<div class="games-social-head">
      <div>
        <h2>Account achievements</h2>
        <p class="sub">Milestones earned across all your games.</p>
      </div>
      <span class="game-social-count">${unlocked} / ${gamesAchievements.length} unlocked</span>
    </div>
    ${gamesAchievements.length
      ? `<div class="games-achievement-grid">${gamesAchievements.map(achievementProgressCard).join("")}</div>`
      : '<div class="empty">No account achievements are available yet.</div>'}`;
}

function renderGameAchievements(game) {
  if (gamesGameAchievementsLoading) {
    return '<section class="games-panel"><h2>Achievements</h2><p class="sub">Loading game achievements…</p></section>';
  }

  if (gamesGameAchievementsError) {
    return `<section class="games-panel"><h2>Achievements</h2>
      <p class="note">${esc(gamesGameAchievementsError)}</p>
      <button class="soft" type="button" data-game-achievements-retry="${Number(game.id)}">Retry</button>
    </section>`;
  }

  const unlocked = gamesGameAchievements.filter(a => a.unlocked_at).length;

  return `<section class="games-panel game-achievements-panel">
    <div class="games-social-head">
      <div>
        <h2>Achievements</h2>
        <p class="sub">Earn badges by playing ${esc(game.title)}.</p>
      </div>
      <span class="game-social-count">${unlocked} / ${gamesGameAchievements.length} unlocked</span>
    </div>
    ${gamesGameAchievements.length
      ? `<div class="games-achievement-grid">${gamesGameAchievements.map(achievementProgressCard).join("")}</div>`
      : '<p class="sub">No achievements are configured for this game yet.</p>'}
  </section>`;
}

function renderGameDetails() {
  const game = gamesSelected;
  const developer = !!game.is_developer;
  const owned = !!game.is_owned;
  const platformOptions = game.game_type==="browser"
    ? '<option value="web">Web</option>'
    : '<option value="windows">Windows</option><option value="linux">Linux</option><option value="macos">macOS</option><option value="web">Web</option><option value="android">Android</option><option value="ios">iOS</option>';

  return `<div class="game-detail">
    <button class="soft" data-games-back>← Back to ${gamesSection==="developer"?"Developer Studio":gamesSection==="library"?"Library":gamesSection==="wishlist"?"Wishlist":"Store"}</button>
    <div class="game-detail-head">
      <div class="game-detail-art">🎮</div>
      <div>
        <h1>${esc(game.title)}</h1>
        <p class="sub">by ${esc(game.developer_name||game.developer_username)} · ${esc(game.genre)}</p>
        <p>${esc(game.summary)}</p>
        <div class="game-tags">
          <span>${esc(gameAiLabel(game))}</span>
          ${game.ai_features?'<span>AI-powered features</span>':""}
          <span>${game.game_type==="browser"?"Browser game":"Native game"}</span>
        </div>
        ${!developer && !owned && game.status==="published" && game.visibility==="public"
          ? '<button class="primary" data-game-claim>＋ Add free to library</button>'
          : owned ? '<span class="game-owned-label">✓ In your library</span>' : ""}
      </div>
    </div>
    <section class="games-panel">
      <h2>About this game</h2>
      <p class="game-description">${esc(game.description||game.summary||"No description yet.")}</p>
      <p class="sub">AI disclosure: ${esc(gameAiLabel(game))}.
        ${game.ai_features?"This game also declares AI-powered features.":"No AI-powered features declared."}
      </p>
      ${authUser && (game.is_wishlisted || (!developer && !owned && game.status==="published" && game.visibility==="public"))
        ? `<button class="soft" type="button" data-game-wishlist-toggle="${Number(game.id)}" data-wishlisted="${game.is_wishlisted ? "true" : "false"}">${game.is_wishlisted ? "★ Remove from wishlist" : "＋ Add to wishlist"}</button>`
        : ""}
      ${(developer || owned) && game.status==="published" && game.visibility!=="private"
        ? '<button class="primary" type="button" data-game-invite-followers>＋ Invite followers</button>'
        : ""}
    </section>
    ${renderGameReviews(game, developer, owned)}
    ${renderGameAchievements(game)}
    ${!developer && owned ? `
      <section class="games-panel game-completion-panel">
        <div>
          <h2>Game completion</h2>
          <p class="sub">Mark this game when you finish it. This is self-reported and can be undone.</p>
        </div>
        <button class="${game.is_completed ? "soft" : "primary"}"
          type="button"
          data-game-completion="${Number(game.id)}"
          data-completed="${game.is_completed ? "true" : "false"}">
          ${game.is_completed ? "✓ Completed · Undo" : "Mark as completed · +100 XP"}
        </button>
      </section>
    ` : ""}
    ${gamesPlayingBuildId ? `
      <section class="games-panel games-player-panel">
        <div class="games-player-heading">
          <h2>Playing ${esc(game.title)}</h2>
          <button class="soft" type="button" data-game-stop>Stop game</button>
        </div>
        <iframe
          class="games-player-frame"
          title="${esc(game.title)}"
          src="http://games.localhost:5180/g/${Number(game.id)}/${Number(gamesPlayingBuildId)}/index.html"
          sandbox="allow-scripts allow-pointer-lock"
          allow="fullscreen"
          allowfullscreen
          referrerpolicy="no-referrer"></iframe>
      </section>` : ""}
    <section class="games-panel">
      <h2>Available builds</h2>
      ${gamesBuilds.length
        ? `<div class="game-build-list">${gamesBuilds.map(b=>`
          <div class="game-build-row">
            <div><b>${esc(gamePlatformLabel(b.platform))} · ${esc(b.version)}</b>
              <small>${esc(b.original_filename)} · ${(Number(b.file_size)/1024/1024).toFixed(1)} MB</small>
              <small>SHA-256: <code>${esc(b.sha256)}</code></small>
            </div>
            ${b.platform==="web"
              ? game.status==="published" && game.visibility!=="private" && b.status==="published"
                ? `<button class="primary" type="button" data-game-play="${Number(b.id)}">▶ Play</button>`
                : `<button class="soft" type="button" disabled title="${esc(b.status!=="published"?"Publish the build":game.status!=="published"?"Publish the game": "Set visibility to Public or Unlisted")}">▶ Play unavailable</button>`
              : ""}
            ${developer ? `<button class="soft game-danger-button" type="button" data-game-build-delete="${Number(b.id)}">Delete build</button>` : ""}
            <a class="soft" href="${API_BASE}/v1/games/${Number(game.id)}/builds/${Number(b.id)}/download">Download build</a>
          </div>`).join("")}</div>`
        : '<p class="sub">No published builds yet.</p>'}
      ${game.game_type==="browser"
        ? '<p class="sub">Web builds launch in the sandboxed browser player.</p>'
        : '<p class="sub">Desktop and mobile packages are downloadable. Native installation and launching require compatible platform-specific clients and signing support.</p>'}
    </section>
    ${developer ? `<section class="games-panel">
      <h2>Developer tools</h2>
      <form id="gameBuildUploadForm" class="games-form">
        <label>Version<input class="search" name="version" maxlength="40" required placeholder="1.0.0"></label>
        <label>Platform<select class="search" name="platform">${platformOptions}</select></label>
        <label>Release notes<textarea class="search" name="release_notes" maxlength="3000" rows="2" placeholder="What's new in this build?"></textarea></label>
        <label>Game build package<input class="search" type="file" name="file" accept=".zip,.apk,.aab,.ipa,application/zip,application/vnd.android.package-archive,application/octet-stream" required></label>
        <button class="primary" type="submit">Upload build</button>
        <span id="gameBuildFeedback" class="games-feedback"></span>
      </form>
      <button class="primary" data-game-publish ${gamesBuilds.some(b=>b.status==="uploaded"||b.status==="published")?"":"disabled"}>Publish game</button>
      <p class="sub">Web and desktop builds use ZIP. Android uses APK or AAB; iOS uses IPA. Packages are stored privately and never executed on the server.</p>
      <button class="soft game-danger-button" type="button" data-game-delete="${Number(game.id)}">Delete game permanently</button>
    </section>` : ""}
  </div>`;
}

async function loadGamesData(force=false) {
  if (gamesLoading || (gamesLoaded&&!force)) return;
  gamesLoading = true;
  gamesError = "";
  const requestId = ++gamesRequestId;

  try {
    const params = new URLSearchParams();
    if (gamesFilters.q.trim()) params.set("q",gamesFilters.q.trim());
    if (gamesFilters.genre) params.set("genre",gamesFilters.genre);
    if (gamesFilters.ai!=="all") params.set("ai",gamesFilters.ai);
    if (gamesFilters.ai_features!=="") params.set("ai_features",gamesFilters.ai_features);

    const tasks = [
      gamesApi("/v1/games?"+params.toString()),
      authUser ? gamesApi("/v1/games/mine") : Promise.resolve([]),
      authUser ? gamesApi("/v1/games/library") : Promise.resolve([]),
      authUser ? gamesApi("/v1/games/wishlist") : Promise.resolve([]),
      authUser ? gamesApi("/v1/games/recently-played") : Promise.resolve([])
    ];
    const [catalog,mine,library,wishlist,recentlyPlayed] = await Promise.all(tasks);
    if (requestId!==gamesRequestId) return;
    gamesCatalog = catalog;
    gamesMine = mine;
    gamesLibrary = library;
    gamesWishlist = wishlist;
    gamesRecentlyPlayed = recentlyPlayed;
    gamesLoaded = true;
  } catch(error) {
    if (requestId!==gamesRequestId) return;
    gamesError = error.message;
  } finally {
    if (requestId===gamesRequestId) {
      gamesLoading = false;
      if (tab==="Games") render();
    }
  }
}

async function openGameDetails(gameId) {
  if (gamesActiveGameId) {
    await stopGamePlaySession({refresh: false});
  }
  gamesPlayingBuildId = 0;
  gamesSelectedId = Number(gameId);
  gamesSelected = null;
  gamesBuilds = [];
  render();

  try {
    const [game,builds] = await Promise.all([
      gamesApi("/v1/games/"+gamesSelectedId),
      gamesApi("/v1/games/"+gamesSelectedId+"/builds")
    ]);
    if (gamesSelectedId!==Number(gameId)) return;
    gamesSelected = game;
    gamesBuilds = builds;
    gamesReviews = [];
    gamesGameAchievements = [];
    gamesGameAchievementsError = "";
    gamesGameAchievementsLoading = false;
    gamesReviewError = "";
    gamesReviewRating = 5;
    gamesReviewSummary = {
      average_rating: Number(game.average_rating) || 0,
      review_count: Number(game.review_count) || 0
    };

    if (game.status === "published" && game.visibility !== "private") {
      await refreshGameReviews(game.id);
    }
    await loadSelectedGameAchievements(game.id);
  } catch(error) {
    gamesError = error.message;
    gamesSelectedId = 0;
  }
  if (tab==="Games") render();
}

async function refreshGameDetails() {
  if (!gamesSelectedId) return;
  await openGameDetails(gamesSelectedId);
}


const GAME_DELETE_CONFIRM_PHRASE = "i am sure and want to delete it";

function openGameDeleteConfirmation(kind, targetId) {
  const deletingGame = kind === "game";
  const gameId = Number(gamesSelectedId);
  const buildId = Number(targetId);
  const build = gamesBuilds.find(item => Number(item.id) === buildId);
  if (!deletingGame && !build) return;

  const label = deletingGame
    ? (gamesSelected?.title || "this game")
    : `${build.platform.toUpperCase()} ${build.version} (${build.original_filename})`;

  modal(`
    <button class="modal-close" id="gameDeleteClose" type="button">×</button>
    <h2>${deletingGame ? "Delete game permanently?" : "Delete build permanently?"}</h2>
    <p class="sub">You are about to delete <b>${esc(label)}</b>.</p>
    <div class="note">
      <b>This action cannot be undone.</b>
      ${deletingGame
        ? "The game, all builds, library ownership records and stored game files will be deleted."
        : "This package and its extracted Web files will be deleted."}
    </div>
    <form id="gameDeleteConfirmForm" class="games-form">
      <label>Type this exact phrase to confirm:
        <input class="search" id="gameDeleteConfirmInput"
          autocomplete="off" autocapitalize="off" spellcheck="false" required>
      </label>
      <code class="game-delete-phrase">${GAME_DELETE_CONFIRM_PHRASE}</code>
      <div class="game-delete-actions">
        <button class="primary game-danger-button" id="gameDeleteSubmit"
          type="submit" disabled>Delete permanently</button>
        <button class="soft" id="gameDeleteCancel" type="button">Cancel</button>
      </div>
    </form>
  `);

  const input = $("#gameDeleteConfirmInput");
  const submit = $("#gameDeleteSubmit");
  const form = $("#gameDeleteConfirmForm");

  $("#gameDeleteClose").addEventListener("click", closeModal);
  $("#gameDeleteCancel").addEventListener("click", closeModal);
  input.addEventListener("input", () => {
    submit.disabled = input.value !== GAME_DELETE_CONFIRM_PHRASE;
  });

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (input.value !== GAME_DELETE_CONFIRM_PHRASE) return;
    submit.disabled = true;

    try {
      const result = await gamesApi(
        deletingGame
          ? `/v1/games/${gameId}`
          : `/v1/games/${gameId}/builds/${buildId}`,
        {
          method: "DELETE",
          headers: {"Content-Type":"application/json"},
          body: JSON.stringify({confirmation:input.value})
        }
      );

      closeModal();
      if (result.cleanup_pending) {
        alert("The database deletion succeeded, but some stored files could not be removed. Check the API log.");
      }

      if (deletingGame) {
        gamesSelectedId = 0;
        gamesSelected = null;
        gamesBuilds = [];
        gamesPlayingBuildId = 0;
        gamesLoaded = false;
        await loadGamesData(true);
      } else {
        if (gamesPlayingBuildId === buildId) gamesPlayingBuildId = 0;
        await refreshGameDetails();
      }
    } catch (error) {
      alert(error.message);
      submit.disabled = false;
    }
  });
}



function loadGamesSocial(force=false, redraw=true) {
  if (!authUser) return Promise.resolve();
  if (gamesSocialPromise) return gamesSocialPromise;
  if (gamesSocialLoaded && !force) return Promise.resolve();

  gamesSocialLoading = true;
  gamesSocialError = "";
  gamesSocialPromise = Promise.all([
    gamesApi("/v1/game-social/friends"),
    gamesApi("/v1/game-social/invitations")
  ]).then(([friends, invitations]) => {
    gamesFriends = friends;
    gamesInvitations = invitations;
    gamesSocialLoaded = true;
  }).catch(error => {
    gamesSocialError = error.message || "Could not load Games social data.";
  }).finally(() => {
    gamesSocialLoading = false;
    gamesSocialPromise = null;
    if (redraw && tab === "Games" && ["friends", "invites"].includes(gamesSection)) render();
  });

  return gamesSocialPromise;
}

async function sendGameInvitations(gameId, inviteeIds) {
  const result = await gamesApi(`/v1/games/${Number(gameId)}/invitations`, {
    method: "POST",
    headers: {"Content-Type":"application/json"},
    body: JSON.stringify({invitee_ids: inviteeIds.map(Number)})
  });
  await loadGamesSocial(true, false);
  return result;
}

async function openGameInvitePicker(friendId) {
  await loadGamesSocial(true, false);

  const available = new Map();
  [...gamesMine, ...gamesLibrary].forEach(game => {
    if (game.status === "published" && game.visibility !== "private" &&
        (game.is_developer || game.is_owned)) {
      available.set(Number(game.id), game);
    }
  });
  const choices = [...available.values()];

  modal(`
    <button class="modal-close" id="gameInvitePickerClose" type="button">×</button>
    <h2>Invite follower to a game</h2>
    <p class="sub">Choose a published game you develop or own.</p>
    ${choices.length ? choices.map(game => `
      <button class="game-invite-choice" type="button" data-friend-invite-game="${Number(game.id)}">
        <b>${esc(game.title)}</b>
        <small>${esc(game.visibility)} · ${esc(game.game_type)}</small>
      </button>
    `).join("") : '<p class="empty">You need a published public or unlisted game that you own before inviting followers.</p>'}
  `);

  $("#gameInvitePickerClose").onclick = closeModal;
  $$("[data-friend-invite-game]").forEach(button => {
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        const result = await sendGameInvitations(Number(button.dataset.friendInviteGame), [friendId]);
        closeModal();
        render();
        alert(result.sent ? "Game invitation sent." : "This follower already has a pending invitation.");
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });
}

async function openGameFollowersInviteModal(gameId) {
  await loadGamesSocial(true, false);
  if (!gamesFriends.length) {
    alert("You don't have any followers to invite yet.");
    return;
  }

  modal(`
    <button class="modal-close" id="gameFollowersInviteClose" type="button">×</button>
    <h2>Invite followers</h2>
    <p class="sub">Pinned favorites appear first.</p>
    <form id="gameFollowersInviteForm" class="games-form">
      <div class="game-invite-follower-list">
        ${gamesFriends.map(friend => `
          <label class="game-invite-follower">
            <input type="checkbox" name="invitee" value="${Number(friend.user_id)}">
            <span>${esc(friend.display_name)} <small>@${esc(friend.username)}</small></span>
            ${friend.is_pinned ? "<b>★</b>" : ""}
          </label>
        `).join("")}
      </div>
      <button class="primary" type="submit">Send invitations</button>
      <span id="gameFollowersInviteFeedback" class="games-feedback"></span>
    </form>
  `);

  $("#gameFollowersInviteClose").onclick = closeModal;
  $("#gameFollowersInviteForm").addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const ids = [...form.querySelectorAll('input[name="invitee"]:checked')]
      .map(input => Number(input.value));
    const feedback = $("#gameFollowersInviteFeedback");
    const button = form.querySelector('button[type="submit"]');

    if (!ids.length) {
      feedback.textContent = "Select at least one follower.";
      return;
    }
    if (ids.length > 50) {
      feedback.textContent = "You can invite up to 50 followers at once.";
      return;
    }

    button.disabled = true;
    feedback.textContent = "Sending invitations…";
    try {
      const result = await sendGameInvitations(gameId, ids);
      closeModal();
      render();
      alert(`${result.sent} invitation(s) sent. ${result.already_pending} already pending.`);
    } catch (error) {
      feedback.textContent = error.message;
      button.disabled = false;
    }
  });
}

function openGameCreateModal() {
  modal(`<button class="modal-close" id="close">×</button>
    <h2>Publish a game</h2>
    <p class="sub">Create a game page under your Katz-box profile.</p>
    <form id="gameCreateForm" class="games-form">
      <label>Game title<input class="search" name="title" maxlength="160" required></label>
      <label>Short description<input class="search" name="summary" maxlength="300" required></label>
      <label>Full description<textarea class="search" name="description" rows="4" maxlength="10000"></textarea></label>
      <label>Genre<select class="search" name="genre">${gameGenres.map(g=>`<option>${esc(g)}</option>`).join("")}</select></label>
      <label>Game type<select class="search" name="game_type"><option value="native">Native desktop game</option><option value="browser">Browser game</option></select></label>
      <label>AI-generated content<select class="search" name="ai_content_level">
        <option value="none">None</option><option value="some">Some</option>
        <option value="mostly">Mostly</option><option value="generated">Entirely AI-generated</option>
      </select></label>
      <label class="games-check"><input type="checkbox" name="ai_features"> Has AI-powered features</label>
      <label>Visibility<select class="search" name="visibility"><option value="private">Private draft</option><option value="public">Public</option><option value="unlisted">Unlisted</option></select></label>
      <button class="primary" type="submit">Create game page</button>
      <span id="gameCreateFeedback" class="games-feedback"></span>
    </form>`);

  $("#close")?.addEventListener("click",closeModal);
  $("#gameCreateForm")?.addEventListener("submit",async event=>{
    event.preventDefault();
    const form=event.currentTarget;
    const values=Object.fromEntries(new FormData(form).entries());
    values.ai_features=form.elements.ai_features.checked;
    const feedback=$("#gameCreateFeedback");
    const button=form.querySelector('button[type="submit"]');
    button.disabled=true;
    try {
      const result=await gamesApi("/v1/games",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify(values)
      });
      closeModal();
      gamesSection="developer";
      gamesSelectedId=Number(result.id);
      gamesLoaded=false;
      await loadGamesData(true);
      await openGameDetails(result.id);
    } catch(error) {
      feedback.textContent=error.message;
      button.disabled=false;
    }
  });
}

function wireGames() {
  $$("[data-game-achievements-retry]").forEach(button => {
    button.addEventListener("click", () =>
      loadSelectedGameAchievements(Number(button.dataset.gameAchievementsRetry))
    );
  });

  $$("[data-games-achievements-retry]").forEach(button => {
    button.addEventListener("click", () => loadGamesAchievements(true));
  });


  $("#gameReviewSignIn")?.addEventListener("click", () => showAuthModal("login"));


  $$("[data-review-rating]").forEach(button => {
    button.addEventListener("click", () => {
      gamesReviewRating = Number(button.dataset.reviewRating);
      const hidden = $("#gameReviewRating");
      if (hidden) hidden.value = String(gamesReviewRating);

      $$(".game-review-stars [data-review-rating]").forEach(star => {
        const selected = Number(star.dataset.reviewRating) <= gamesReviewRating;
        star.classList.toggle("selected", selected);
        star.setAttribute("aria-pressed",
          String(Number(star.dataset.reviewRating) === gamesReviewRating));
      });
    });
  });

  $("#gameReviewForm")?.addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const button = form.querySelector('button[type="submit"]');
    const gameId = Number(gamesSelectedId);
    button.disabled = true;

    try {
      await gamesApi(`/v1/games/${gameId}/reviews`, {
        method: "POST",
        headers: {"Content-Type":"application/json"},
        body: JSON.stringify({
          rating: Number(form.elements.rating.value),
          body: form.elements.body.value
        })
      });

      await refreshGameReviews(gameId);
      await loadGamesData(true);
    } catch (error) {
      alert(error.message);
      button.disabled = false;
    }
  });

  $$("[data-game-review-delete]").forEach(button => {
    button.addEventListener("click", async () => {
      const gameId = Number(button.dataset.gameReviewDelete);
      if (!confirm("Delete your review for this game?")) return;

      button.disabled = true;
      try {
        await gamesApi(`/v1/games/${gameId}/reviews`, {method:"DELETE"});
        gamesReviewRating = 5;
        await refreshGameReviews(gameId);
        await loadGamesData(true);
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });


  $$("[data-game-wishlist-toggle]").forEach(button => {
    button.addEventListener("click", async () => {
      const gameId = Number(button.dataset.gameWishlistToggle);
      const wasWishlisted = button.dataset.wishlisted === "true";

      if (!Number.isSafeInteger(gameId) || gameId <= 0) return;

      button.disabled = true;
      try {
        await gamesApi(`/v1/games/${gameId}/wishlist`, {
          method: wasWishlisted ? "DELETE" : "POST"
        });

        await loadGamesData(true);

        if (gamesSelectedId === gameId) {
          await refreshGameDetails();
        }
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });

  $("#gamesFriendsFilter")?.addEventListener("submit", event => {
    event.preventDefault();
    gamesFriendsQuery = event.currentTarget.elements.q.value;
    render();
  });

  $$("[data-games-social-refresh]").forEach(button => {
    button.addEventListener("click", () => loadGamesSocial(true));
  });

  $$("[data-friend-pin]").forEach(button => {
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await gamesApi(`/v1/game-social/friends/${Number(button.dataset.friendPin)}/pin`, {
          method: "POST"
        });
        await loadGamesSocial(true);
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });

  $$("[data-friend-unpin]").forEach(button => {
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await gamesApi(`/v1/game-social/friends/${Number(button.dataset.friendUnpin)}/pin`, {
          method: "DELETE"
        });
        await loadGamesSocial(true);
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });

  $$("[data-friend-invite]").forEach(button => {
    button.addEventListener("click", () =>
      openGameInvitePicker(Number(button.dataset.friendInvite))
    );
  });

  $$("[data-friend-profile]").forEach(button => {
    button.addEventListener("click", () => openProfile(button.dataset.friendProfile));
  });

  $$("[data-game-invite-followers]").forEach(button => {
    button.addEventListener("click", () => openGameFollowersInviteModal(gamesSelectedId));
  });

  $$("[data-game-invitation-respond]").forEach(button => {
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await gamesApi(
          `/v1/game-social/invitations/${Number(button.dataset.gameInvitationRespond)}/respond`,
          {
            method: "POST",
            headers: {"Content-Type":"application/json"},
            body: JSON.stringify({response: button.dataset.response})
          }
        );
        await loadGamesSocial(true);
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });

  $$("[data-game-invitation-cancel]").forEach(button => {
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await gamesApi(
          `/v1/game-social/invitations/${Number(button.dataset.gameInvitationCancel)}`,
          {method: "DELETE"}
        );
        await loadGamesSocial(true);
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });


  $$("[data-game-delete]").forEach(button => {
    button.addEventListener("click", () => openGameDeleteConfirmation("game", button.dataset.gameDelete));
  });
  $$("[data-game-build-delete]").forEach(button => {
    button.addEventListener("click", () => openGameDeleteConfirmation("build", button.dataset.gameBuildDelete));
  });

  $$("[data-games-section]").forEach(button=>{
    button.addEventListener("click",()=>{
      gamesSection=button.dataset.gamesSection;
      gamesSelectedId=0;
      gamesSelected=null;
      render();
    });
  });

  $$("[data-game-open]").forEach(button=>{
    button.addEventListener("click",()=>openGameDetails(button.dataset.gameOpen));
  });

  $$("[data-games-create]").forEach(button=>{
    button.addEventListener("click",()=>{
      if (!authUser) { showAuthModal("login"); return; }
      openGameCreateModal();
    });
  });

  $("#gamesSignIn")?.addEventListener("click",()=>showAuthModal("login"));

  $("#gamesFilterForm")?.addEventListener("submit",event=>{
    event.preventDefault();
    const form=event.currentTarget;
    gamesFilters={
      q:form.elements.q.value,
      genre:form.elements.genre.value,
      ai:form.elements.ai.value,
      ai_features:form.elements.ai_features.value
    };
    loadGamesData(true);
  });

  $$("[data-games-retry]").forEach(button=>{
    button.addEventListener("click",()=>loadGamesData(true));
  });

  $$("[data-games-back]").forEach(button=>{
    button.addEventListener("click",()=>{
      gamesSelectedId=0;
      gamesSelected=null;
      gamesBuilds=[];
      render();
    });
  });

  $$("[data-game-claim]").forEach(button=>{
    button.addEventListener("click",async()=>{
      button.disabled=true;
      try {
        await gamesApi(`/v1/games/${gamesSelectedId}/claim`,{method:"POST"});
        await loadGamesData(true);
        await loadGamesProgression(true);
        await refreshGameDetails();
      } catch(error) {
        alert(error.message);
        button.disabled=false;
      }
    });
  });

  $$("[data-game-completion]").forEach(button=>{
    button.addEventListener("click",async()=>{
      const gameId = Number(button.dataset.gameCompletion);
      const completed = button.dataset.completed === "true";
      button.disabled = true;

      try {
        await gamesApi(`/v1/games/${gameId}/complete`, {
          method: completed ? "DELETE" : "POST"
        });
        await loadGamesProgression(true);
        await refreshGameDetails();
        if (gamesSection === "library") await loadGamesData(true);
      } catch(error) {
        alert(error.message);
        button.disabled = false;
      }
    });
  });

  $$("[data-games-progression-retry]").forEach(button=>{
    button.addEventListener("click",()=>loadGamesProgression(true));
  });

  $$("[data-games-leaderboard-retry]").forEach(button=>{
    button.addEventListener("click",()=>loadGamesLeaderboard(true));
  });

  $$("[data-gamer-leaderboard-profile]").forEach(button=>{
    button.addEventListener("click",()=>openProfile(button.dataset.gamerLeaderboardProfile));
  });

  $$("[data-games-season-refresh]").forEach(button=>{
    button.addEventListener("click",()=>loadGamesSeason(true));
  });

  $("#gamesSeasonArchiveSelect")?.addEventListener("change", async event => {
    const value = event.currentTarget.value;

    if (value === "current") {
      gamesSeasonSelectedArchiveId = 0;
      gamesSeasonArchiveData = null;
      gamesSeasonArchiveDataError = "";
      gamesSeasonArchiveRequestId++;
      render();
      return;
    }

    gamesSeasonSelectedArchiveId = Number(value) || 0;
    render();
    await loadGamesSeasonArchive(gamesSeasonSelectedArchiveId);
  });

  $$("[data-games-season-archive-retry]").forEach(button=>{
    button.addEventListener("click",()=>loadGamesSeasonArchive(gamesSeasonSelectedArchiveId));
  });

  $$("[data-season-player-profile]").forEach(button=>{
    button.addEventListener("click",()=>openProfile(button.dataset.seasonPlayerProfile));
  });

  $$("[data-game-publish]").forEach(button=>{
    button.addEventListener("click",async()=>{
      if (!confirm("Publish this game and its uploaded builds?")) return;
      button.disabled=true;
      try {
        await gamesApi(`/v1/games/${gamesSelectedId}/publish`,{method:"POST"});
        await loadGamesData(true);
        await refreshGameDetails();
      } catch(error) {
        alert(error.message);
        button.disabled=false;
      }
    });
  });

  $$("[data-game-play]").forEach(button=>{
    button.addEventListener("click",async()=>{
      button.disabled = true;
      await startGamePlaySession(gamesSelectedId, Number(button.dataset.gamePlay));
    });
  });

  $$("[data-game-stop]").forEach(button=>{
    button.addEventListener("click",async()=>{
      button.disabled = true;
      await stopGamePlaySession();
    });
  });

  $("#gameBuildUploadForm")?.addEventListener("submit",async event=>{
    event.preventDefault();
    const form=event.currentTarget;
    const file=form.elements.file.files[0];
    const feedback=$("#gameBuildFeedback");
    const button=form.querySelector('button[type="submit"]');

    if (!file) return;

    const platform=form.elements.platform.value;
    const extension=file.name.split(".").pop().toLowerCase();
    const allowedExtensions={
      windows:["zip"], linux:["zip"], macos:["zip"], web:["zip"],
      android:["apk","aab"], ios:["ipa"]
    }[platform] || [];

    if (!allowedExtensions.includes(extension)) {
      feedback.textContent=`For ${gamePlatformLabel(platform)}, use: ${allowedExtensions.map(x=>"."+x).join(" or ")}.`;
      return;
    }

    if (file.size>2*1024*1024*1024) {
      feedback.textContent="The build package exceeds the 2 GB limit.";
      return;
    }

    button.disabled=true;
    feedback.textContent="Uploading build…";
    try {
      await gamesApi(`/v1/games/${gamesSelectedId}/builds`,{
        method:"POST",
        body:new FormData(form)
      });
      await loadGamesData(true);
      await refreshGameDetails();
    } catch(error) {
      feedback.textContent=error.message;
      button.disabled=false;
    }
  });
}

function music(){
  return `${header("Katz Music","Your artist space. Upload masters, manage releases, and track processing.")}<div id="musicContent"><div class="empty">Loading your music workspace…</div></div>`;
}

async function musicApi(path, options={}){
  const response = await fetch(API_BASE + ""+path,{
    credentials:"include",
    headers:{"Accept":"application/json",...(options.headers||{})},
    ...options
  });
  const data = await response.json().catch(()=>({}));
  if(!response.ok){
    const error = new Error(data.error||data.message||"Request failed (HTTP "+response.status+")");
    error.status = response.status;
    throw error;
  }
  return data;
}

function musicArtistForm(artist){
  return `<section class="music-panel">
    <div class="music-section-head"><div><h2>Artist profile</h2><p class="sub">Your public artist identity.</p></div></div>
    <form id="musicArtistForm" class="music-form">
      <label>Artist name<input class="search" id="musicArtistName" maxlength="80" required value="${esc(artist?.artist_name||"")}" placeholder="Your artist or project name"></label>
      <label>Bio<textarea class="search" id="musicArtistBio" maxlength="2000" rows="3" placeholder="Tell listeners about your music…">${esc(artist?.bio||"")}</textarea></label>
      <button class="primary" type="submit">${artist?"Save artist profile":"Create artist profile"}</button>
      <span class="music-feedback" id="musicArtistFeedback"></span>
    </form>
  </section>`;
}

function musicLyricsEditor(track){
  const id = Number(track.id);
  return `<section class="music-lyrics-editor" data-music-lyrics-editor="${id}" hidden>
    <form class="music-lyrics-form" data-music-lyrics-form="${id}">
      <div class="music-upload-fields">
        <label>Language code
          <input class="search" name="language_code" maxlength="16"
            pattern="[A-Za-z0-9]+(-[A-Za-z0-9]+)*" value="en" required>
        </label>
        <label>Lyrics visibility
          <select class="search" name="status">
            <option value="draft">Draft — only you can see these</option>
            <option value="published">Published — visible with the release</option>
          </select>
        </label>
      </div>
      <label>Lyrics text
        <textarea class="search" name="lyrics_text" maxlength="100000"
          rows="5" placeholder="Enter the lyrics…"></textarea>
      </label>
      <label>Timed lines (optional)
        <textarea class="search" name="timed_lines" rows="5"
          placeholder="0 --> 2500 | First lyric line&#10;2500 --> 5000 | Second lyric line"></textarea>
      </label>
      <p class="sub">Timed format: start_ms --> end_ms | lyric text. Plain lines are also supported, including commas.</p>
      <div class="music-lyrics-actions">
        <button class="primary" type="submit">Save lyrics</button>
        <button class="soft" type="button" data-music-lyrics-reload="${id}">Reload saved lyrics</button>
        <span class="music-feedback" data-music-lyrics-feedback="${id}" aria-live="polite"></span>
      </div>
    </form>
  </section>`;
}

async function loadMusicLyricsIntoEditor(trackId, editor){
  const form = editor?.querySelector("[data-music-lyrics-form]");
  if(!form) return;

  const language = form.elements.language_code.value.trim();
  const feedback = editor.querySelector("[data-music-lyrics-feedback]");
  if(!language){
    feedback.textContent = "Enter a language code first.";
    return;
  }

  feedback.textContent = "Loading saved lyrics…";
  try{
    const lyrics = await musicApi(
      "/v1/music/tracks/"+trackId+"/lyrics/"+encodeURIComponent(language)
    );
    form.elements.lyrics_text.value = lyrics.lyrics_text || "";
    form.elements.status.value = lyrics.status || "draft";
    form.elements.timed_lines.value = (lyrics.lines || []).map(line =>
      line.start_ms == null || line.end_ms == null
        ? line.text
        : `${line.start_ms} --> ${line.end_ms} | ${line.text}`
    ).join("\n");
    feedback.textContent = "Saved lyrics loaded.";
  }catch(error){
    if(error.status === 404){
      form.elements.lyrics_text.value = "";
      form.elements.status.value = "draft";
      form.elements.timed_lines.value = "";
      feedback.textContent = "No saved lyrics for this language yet.";
    }else{
      feedback.textContent = error.message;
    }
  }
}

function parseMusicTimedLines(value){
  const rows = value.split(/\r?\n/).map(line=>line.trim()).filter(Boolean);
  if(rows.length > 1000) throw new Error("A maximum of 1,000 lyric lines is allowed.");

  return rows.map((row,index)=>{
    const timed = row.match(/^(\d+)\s*-->\s*(\d+)\s*\|\s*(.*)$/);
    if(!timed){
      if(row.length > 2000){
        throw new Error(`Lyric line ${index+1} exceeds 2,000 characters.`);
      }
      return {start_ms:null,end_ms:null,text:row};
    }

    const start = Number(timed[1]);
    const end = Number(timed[2]);
    const text = timed[3].trim();

    if(!Number.isSafeInteger(start) || !Number.isSafeInteger(end) ||
       start < 0 || end <= start || !text){
      throw new Error(`Timed line ${index+1} has invalid timestamps or empty text.`);
    }
    if(text.length > 2000){
      throw new Error(`Lyric line ${index+1} exceeds 2,000 characters.`);
    }
    return {start_ms:start,end_ms:end,text};
  });
}

function musicCreditsEditor(kind,id){
  const key = `${kind}:${Number(id)}`;
  return `<section class="music-credits-editor" data-music-credits-editor="${key}">
    <button class="soft" type="button" data-music-credits-toggle="${key}"
      aria-expanded="false">Credits</button>
    <div class="music-credits-content" data-music-credits-content="${key}" hidden>
      <form class="music-credits-form" data-music-credit-form="${key}">
        <label>Contributor name
          <input class="search" name="credited_name" maxlength="160"
            placeholder="Name of contributor" required>
        </label>
        <div class="music-upload-fields">
          <label>Role
            <select class="search" name="role">
              <option>Producer</option>
              <option>Composer</option>
              <option>Songwriter</option>
              <option>Lyricist</option>
              <option>Performer</option>
              <option>Vocalist</option>
              <option>Featured artist</option>
              <option>Remixer</option>
              <option>Recording engineer</option>
              <option>Mixing engineer</option>
              <option>Mastering engineer</option>
              <option>Other</option>
            </select>
          </label>
          <label>Display order
            <input class="search" name="display_order" type="number"
              min="0" max="10000" value="0">
          </label>
        </div>
        <button class="soft" type="submit">＋ Add credit</button>
      </form>
      <p class="music-feedback" data-music-credits-feedback="${key}" aria-live="polite"></p>
      <div class="music-credit-list" data-music-credit-list="${key}">
        <p class="sub">Open credits to load contributors.</p>
      </div>
    </div>
  </section>`;
}

async function loadMusicCreditsIntoEditor(kind,id,content){
  const key = `${kind}:${Number(id)}`;
  const list = content?.querySelector(`[data-music-credit-list="${key}"]`);
  const feedback = content?.querySelector(`[data-music-credits-feedback="${key}"]`);
  if(!list) return;

  list.innerHTML = '<p class="sub">Loading credits…</p>';
  try{
    const credits = await musicApi(`/v1/music/${kind === "release" ? "releases" : "tracks"}/${id}/credits`);
    list.innerHTML = credits.length ? credits.map(credit=>`
      <div class="music-credit-row">
        <div>
          <b>${esc(credit.credited_name || credit.artist_name || "Katz Music artist")}</b>
          <small>${esc(credit.role)} · order ${Number(credit.display_order)||0}</small>
        </div>
        <button class="soft" type="button" data-music-credit-delete="${Number(credit.id)}"
          aria-label="Remove ${esc(credit.role)} credit">Remove</button>
      </div>
    `).join("") : '<p class="sub">No credits added yet.</p>';

    list.querySelectorAll("[data-music-credit-delete]").forEach(button=>{
      button.addEventListener("click",async()=>{
        if(!confirm("Remove this contributor credit?")) return;
        button.disabled = true;
        if(feedback) feedback.textContent = "Removing credit…";
        try{
          await musicApi(`/v1/music/credits/${button.dataset.musicCreditDelete}`,{
            method:"DELETE"
          });
          await loadMusicCreditsIntoEditor(kind,id,content);
          if(feedback) feedback.textContent = "Credit removed.";
        }catch(error){
          if(feedback) feedback.textContent = error.message;
          button.disabled = false;
        }
      });
    });
  }catch(error){
    list.innerHTML = '<p class="sub">Could not load credits.</p>';
    if(feedback) feedback.textContent = error.message;
  }
}

function musicReleaseMetadataFields(){
  return `
    <div class="music-upload-fields">
      <label>Edition<input class="search" name="edition" maxlength="80" required value="standard"></label>
      <label>Catalog number<input class="search" name="catalog_number" maxlength="80" placeholder="Optional"></label>
      <label>UPC / EAN<input class="search" name="upc" maxlength="14" inputmode="numeric" pattern="[0-9]{12,14}" placeholder="12–14 digits"></label>
      <label>Language code<input class="search" name="language_code" maxlength="16" placeholder="e.g. en or en-US"></label>
    </div>
    <label><input name="is_explicit" type="checkbox"> Explicit content</label>`;
}

function musicReleaseCard(release){
  const tracks = release.tracks||[];
  const tracksReady = tracks.length > 0 && tracks.every(track=>track.status==="ready");
  const tracksHtml = tracks.length ? tracks.map(track=>{
    const trackId = Number(track.id);
    return `
    <div class="music-track-wrap">
      <div class="music-track">
        <div class="music-track-number">${track.disc_number||1}.${track.track_number}</div>
        <div class="music-track-info"><b>${esc(track.title)}</b><small>${esc(track.source_format||"audio").toUpperCase()} · ${track.duration_ms ? (track.duration_ms/1000).toFixed(1)+" sec" : "Duration pending"}</small></div>
        <span class="music-status ${track.status==="ready"?"ready":""}">${esc(track.status)}</span>
        ${track.status==="ready"?`<button class="soft" type="button" data-add-playlist-content data-content-type="track" data-content-id="${trackId}">＋ Playlist</button>`:""}
        <button class="soft" type="button" data-music-lyrics-toggle="${trackId}" aria-expanded="false">♫ Lyrics</button>
      </div>
      ${musicLyricsEditor(track)}
      ${musicCreditsEditor("track",trackId)}
    </div>`;
  }).join("") : '<p class="sub">No tracks uploaded yet.</p>';

  return `<article class="music-release">
    <div class="music-release-head">
      <div><h3>${esc(release.title)}</h3><p class="sub">${esc(release.release_type)} · ${esc(release.visibility)} · ${esc(release.status)}</p></div>
      <div class="music-release-actions">
        ${release.scheduled_at
          ? `<button class="soft" type="button" data-music-cancel-schedule="${Number(release.id)}">Cancel schedule</button>`
          : (release.status==="draft" || release.status==="processing")
            ? `<button class="primary" type="button" data-music-publish="${Number(release.id)}">Publish release</button>`
            : ""}
        <button class="soft" type="button" data-music-refresh="${release.id}">↻ Refresh</button>
      </div>
    </div>
    <p class="music-feedback" data-publish-feedback="${Number(release.id)}"></p>
    ${release.scheduled_at
      ? `<p class="music-scheduled-note">Scheduled to publish ${esc(formatLiveSchedule(release.scheduled_at))} · your local time.</p>`
      : ""}
    ${!release.scheduled_at && release.status==="draft" && tracksReady ? `
      <form class="music-schedule-form" data-schedule-release="${Number(release.id)}">
        <label>Schedule publication
          <input class="search" name="scheduled_at" type="datetime-local"
            min="${localDateTimeInputValue(new Date(Date.now()+2*60*1000))}"
            max="${localDateTimeInputValue(new Date(Date.now()+365*24*60*60*1000))}"
            value="${localDateTimeInputValue(new Date(Date.now()+60*60*1000))}" required>
        </label>
        <button class="soft" type="submit">Schedule release</button>
      </form>` : ""}
    ${release.cover_url?`<img class="music-cover-preview" crossorigin="use-credentials" src="${API_BASE}${release.cover_url}" alt="Cover art for ${esc(release.title)}">`:""}
    ${release.status==="draft"?`<form class="music-cover-form" data-cover-release="${release.id}"><label>Release cover <input class="search" type="file" name="file" accept=".jpg,.jpeg,.png,.webp,image/jpeg,image/png,image/webp" required></label><p class="sub">JPEG, PNG or WebP · maximum 8 MiB.</p><button class="soft" type="submit">Upload cover art</button><span class="music-feedback" data-cover-feedback></span></form>`:""}
    ${release.description?`<p class="sub">${esc(release.description)}</p>`:""}
    ${release.status==="draft"?`
      <form class="music-form music-metadata-form" data-metadata-release="${Number(release.id)}">
        <h4>Release metadata</h4>
        <input type="hidden" name="title" value="${esc(release.title)}">
        <input type="hidden" name="description" value="${esc(release.description||"")}">
        <input type="hidden" name="release_type" value="${esc(release.release_type)}">
        <input type="hidden" name="visibility" value="${esc(release.visibility)}">
        <div class="music-upload-fields">
          <label>Edition<input class="search" name="edition" maxlength="80" required value="${esc(release.edition||"standard")}"></label>
          <label>Catalog number<input class="search" name="catalog_number" maxlength="80" value="${esc(release.catalog_number||"")}" placeholder="Optional"></label>
          <label>UPC / EAN<input class="search" name="upc" maxlength="14" inputmode="numeric" pattern="[0-9]{12,14}" value="${esc(release.upc||"")}" placeholder="12–14 digits"></label>
          <label>Language code<input class="search" name="language_code" maxlength="16" value="${esc(release.language_code||"")}" placeholder="e.g. en or en-US"></label>
        </div>
        <label><input name="is_explicit" type="checkbox" ${release.is_explicit?"checked":""}> Explicit content</label>
        <button class="soft" type="submit">Save release metadata</button>
        <span class="music-feedback" data-metadata-feedback></span>
      </form>`:""}
    <div class="music-track-list">${tracksHtml}</div>
    ${musicCreditsEditor("release",Number(release.id))}
    ${release.status==="draft"?`
      <form class="music-upload-form" data-upload-release="${release.id}">
        <h4>＋ Add a track</h4>
        <div class="music-upload-fields">
          <label>Track title<input class="search" name="title" maxlength="160" required placeholder="Track title"></label>
          <label>Track number<input class="search" name="track_number" type="number" min="1" max="999" required value="${tracks.length+1}"></label>
        </div>
        <label>Audio master <input class="search" name="file" type="file" accept=".wav,.flac,audio/wav,audio/flac" required></label>
        <p class="sub">Accepted formats: PCM WAV or FLAC. Maximum file size: 105 MiB.</p>
        <button class="primary" type="submit">Upload track</button>
        <span class="music-feedback" data-upload-feedback></span>
      </form>`:""}
  </article>`;
}

async function loadMusicData(){
  const root=$("#musicContent");
  if(!root || tab!=="Music") return;
  const version=++musicLoadVersion;

  if(!authUser){
    root.innerHTML='<div class="empty">Sign in to manage your music.<br><button class="primary" id="musicSignIn" style="margin-top:12px">Sign in</button></div>';
    $("#musicSignIn")?.addEventListener("click",()=>showAuthModal("login"));
    return;
  }

  root.innerHTML='<div class="empty">Loading artist profile and releases…</div>';

  try{
    let artist=null;
    try{
      artist=await musicApi("/v1/music/artist/me");
    }catch(error){
      if(error.status !== 404) throw error;
    }

    const releases=await musicApi("/v1/music/releases");
    if(version!==musicLoadVersion || tab!=="Music") return;

    const detailed=await Promise.all((Array.isArray(releases)?releases:[]).map(async release=>{
      try{
        return await musicApi("/v1/music/releases/"+release.id+"/manage");
      }catch(error){
        return {...release,tracks:[],manage_error:error.message};
      }
    }));

    if(version!==musicLoadVersion || tab!=="Music") return;

    const libraryResult = await musicApi("/v1/music/library");
    const libraryTracks = Array.isArray(libraryResult) ? libraryResult : [];

    if(version!==musicLoadVersion || tab!=="Music") return;

    const librarySection = `
      <section class="music-panel">
        <div class="music-section-head">
          <div>
            <h2>Music library</h2>
            <p class="sub">${libraryTracks.length} playable track${libraryTracks.length===1?"":"s"} · Your music and public releases</p>
          </div>
          <button class="primary" type="button" id="musicLibraryPlayAll"
            ${libraryTracks.length ? "" : "disabled"}>▶ Play all</button>
        </div>
        <div class="music-track-list">
          ${libraryTracks.length ? libraryTracks.map((track,index)=>{
            const ms = Math.max(0,Number(track.duration_ms)||0);
            const duration = Math.floor(ms/60000)+":"+
              String(Math.floor(ms/1000)%60).padStart(2,"0");
            return `
              <article class="music-track">
                <span class="music-track-number">${index+1}</span>
                <div class="music-track-info">
                  <b>${esc(track.title || "Untitled track")}</b>
                  <small>${esc(track.artist_name || "Unknown artist")} · ${esc(track.track_release_title || "Music release")} · ${duration}</small>
                </div>
                <button class="soft" type="button"
                  data-music-library-play="${index}">▶ Play</button>
              </article>`;
          }).join("") : '<div class="empty">No playable tracks yet. Your ready tracks and public releases will appear here.</div>'}
        </div>
      </section>`;

    let musicVideos = [];
    if (artist) {
      try {
        musicVideos = await musicApi("/v1/music/videos");
      } catch (error) {
        console.warn("Could not load music videos:", error.message);
      }
    }

    const musicVideoSection = artist ? `
      <section class="music-panel">
        <div class="music-section-head">
          <div>
            <h2>Upload music video</h2>
            <p class="sub">Upload an official video, visualizer, or performance. It will be processed in your video library.</p>
          </div>
        </div>
        <form id="musicVideoUploadForm" class="music-form">
          <label>Video title
            <input class="search" name="title" maxlength="160" required placeholder="Music video title">
          </label>
          <label>Description
            <textarea class="search" name="description" maxlength="3000" rows="2" placeholder="Optional description"></textarea>
          </label>
          <div class="music-upload-fields">
            <label>Link to release or track
              <select class="search" name="association">
                <option value="">No linked release or track</option>
                ${detailed.flatMap(release => [
                  `<option value="release:${Number(release.id)}">Release: ${esc(release.title)}</option>`,
                  ...(release.tracks||[]).map(track =>
                    `<option value="track:${Number(track.id)}">Track: ${esc(track.title)} — ${esc(release.title)}</option>`
                  )
                ]).join("")}
              </select>
            </label>
            <label>Visibility
              <select class="search" name="visibility">
                <option value="private">Private</option>
                <option value="unlisted">Unlisted</option>
                <option value="public">Public</option>
              </select>
            </label>
          </div>
          <label>Video file
            <input class="search" name="file" type="file" accept=".mp4,.webm,.mov,.mkv,video/mp4,video/webm,video/quicktime" required>
          </label>
          <p class="sub">MP4, WebM, MOV, or MKV · maximum 512 MiB · videos are processed in the background.</p>
          <button class="primary" type="submit">Upload music video</button>
          <span class="music-feedback" id="musicVideoUploadFeedback"></span>
        </form>
        <div class="music-video-library">
          <h3>Your music videos</h3>
          ${musicVideos.length ? musicVideos.map(video => `
            <article class="music-track">
              <div class="music-track-info">
                <b>${esc(video.title)}</b>
                <small>${esc(video.visibility)} · ${Number(video.view_count||0).toLocaleString()} views</small>
              </div>
              <span class="music-status ${video.status==="ready"?"ready":""}">${esc(video.status)}</span>
              ${video.status==="ready" ? `<a class="soft" href="${API_BASE}/v1/videos/${Number(video.video_id)}/stream" target="_blank" rel="noopener">Open video</a>` : ""}
            </article>
          `).join("") : '<p class="sub">No music videos uploaded yet.</p>'}
        </div>
      </section>` : "";

    root.innerHTML = librarySection + musicArtistForm(artist) +
      (artist ? `
        <section class="music-panel">
          <div class="music-section-head"><div><h2>Upload audio music</h2><p class="sub">Create a release, then upload WAV or FLAC audio masters as tracks below.</p></div></div>
          <form id="musicReleaseForm" class="music-form">
            <label>Release title<input class="search" id="musicReleaseTitle" maxlength="160" required placeholder="Release title"></label>
            <label>Description<textarea class="search" id="musicReleaseDescription" maxlength="3000" rows="2" placeholder="Optional release description"></textarea></label>
            <div class="music-upload-fields">
              <label>Release type<select class="search" id="musicReleaseType"><option value="single">Single</option><option value="ep">EP</option><option value="album">Album</option><option value="compilation">Compilation</option></select></label>
              <label>Visibility<select class="search" id="musicReleaseVisibility"><option value="private">Private</option><option value="unlisted">Unlisted</option><option value="public">Public</option></select></label>
            </div>
            ${musicReleaseMetadataFields()}
<button class="primary" type="submit">Create draft release</button>
            <span class="music-feedback" id="musicReleaseFeedback"></span>
          </form>
        </section>` : `
        <section class="music-panel"><div class="empty">Create your artist profile first. Then you can start a release and upload tracks.</div></section>`) +
      `<section class="music-panel"><div class="music-section-head"><div><h2>Your releases</h2><p class="sub">${detailed.length} release${detailed.length===1?"":"s"}</p></div><button class="soft" id="musicReload">↻ Reload</button></div>
      ${detailed.length?detailed.map(musicReleaseCard).join(""):'<div class="empty">No releases yet. Create your first draft above.</div>'}</section>` + musicVideoSection;

    wireMusic(libraryTracks);
  }catch(error){
    if(version!==musicLoadVersion || tab!=="Music") return;
    root.innerHTML=`<div class="empty">Could not load Music: ${esc(error.message)}<br><button class="soft" id="musicRetry" style="margin-top:12px">Try again</button></div>`;
    $("#musicRetry")?.addEventListener("click",loadMusicData);
  }
}

function wireMusic(libraryTracks = []){
  $("#musicLibraryPlayAll")?.addEventListener("click",()=>{
    startPlaylistVideoPlayback(libraryTracks,0);
  });

  $$("[data-music-library-play]").forEach(button=>{
    button.addEventListener("click",()=>{
      const index = Number(button.dataset.musicLibraryPlay);
      if(Number.isInteger(index)){
        startPlaylistVideoPlayback(libraryTracks,index);
      }
    });
  });

  $$("[data-metadata-release]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const field=name=>form.elements.namedItem(name);
      const button=form.querySelector('button[type="submit"]');
      const feedback=form.querySelector("[data-metadata-feedback]");
      button.disabled=true;
      feedback.textContent="Saving…";
      try{
        await musicApi("/v1/music/releases/"+form.dataset.metadataRelease,{
          method:"PUT",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({
            title:field("title").value,
            description:field("description").value,
            release_type:field("release_type").value,
            visibility:field("visibility").value,
            edition:field("edition").value.trim(),
            catalog_number:field("catalog_number").value.trim() || null,
            upc:field("upc").value.trim() || null,
            language_code:field("language_code").value.trim() || null,
            is_explicit:field("is_explicit").checked
          })
        });
        await loadMusicData();
      }catch(error){
        feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $$("[data-music-credits-toggle]").forEach(button=>{
    button.addEventListener("click",async()=>{
      const key = button.dataset.musicCreditsToggle;
      const [kind,id] = key.split(":");
      const content = $(`[data-music-credits-content="${key}"]`);
      if(!content) return;

      content.hidden = !content.hidden;
      button.setAttribute("aria-expanded",String(!content.hidden));
      if(!content.hidden) await loadMusicCreditsIntoEditor(kind,id,content);
    });
  });

  $$("[data-music-credit-form]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const [kind,id] = form.dataset.musicCreditForm.split(":");
      const feedback = form.parentElement.querySelector(
        `[data-music-credits-feedback="${kind}:${id}"]`
      );
      const button = form.querySelector('button[type="submit"]');
      const name = form.elements.credited_name.value.trim();
      const role = form.elements.role.value.trim();
      const order = Number(form.elements.display_order.value);

      if(!name || name.length > 160 || !role || role.length > 80 ||
         !Number.isInteger(order) || order < 0 || order > 10000){
        feedback.textContent = "Check the contributor name, role and display order.";
        return;
      }

      button.disabled = true;
      feedback.textContent = "Adding credit…";
      try{
        await musicApi(
          `/v1/music/${kind === "release" ? "releases" : "tracks"}/${id}/credits`,
          {
            method:"POST",
            headers:{"Content-Type":"application/json"},
            body:JSON.stringify({
              credited_name:name,
              role,
              display_order:order
            })
          }
        );
        form.reset();
        form.elements.display_order.value = "0";
        await loadMusicCreditsIntoEditor(
          kind,id,form.closest("[data-music-credits-content]")
        );
        feedback.textContent = "Contributor credit added.";
      }catch(error){
        feedback.textContent = error.message;
      }finally{
        button.disabled = false;
      }
    });
  });


  $$("[data-music-lyrics-toggle]").forEach(button=>{
    button.addEventListener("click",async()=>{
      const trackId = button.dataset.musicLyricsToggle;
      const editor = $(`[data-music-lyrics-editor="${trackId}"]`);
      if(!editor) return;

      editor.hidden = !editor.hidden;
      button.setAttribute("aria-expanded",String(!editor.hidden));
      if(!editor.hidden) await loadMusicLyricsIntoEditor(trackId,editor);
    });
  });

  $$("[data-music-lyrics-reload]").forEach(button=>{
    button.addEventListener("click",()=>{
      const trackId = button.dataset.musicLyricsReload;
      const editor = $(`[data-music-lyrics-editor="${trackId}"]`);
      loadMusicLyricsIntoEditor(trackId,editor);
    });
  });

  $$("[data-music-lyrics-form]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const trackId = form.dataset.musicLyricsForm;
      const feedback = form.querySelector("[data-music-lyrics-feedback]");
      const button = form.querySelector('button[type="submit"]');
      const language = form.elements.language_code.value.trim();
      const parts = language.split("-");

      if(language.length < 2 || language.length > 16 ||
         !parts.every(part=>part.length >= 1 && part.length <= 8 &&
           /^[A-Za-z0-9]+$/.test(part))){
        feedback.textContent = "Enter a valid language code.";
        return;
      }

      let lines;
      try{
        lines = parseMusicTimedLines(form.elements.timed_lines.value);
      }catch(error){
        feedback.textContent = error.message;
        return;
      }

      button.disabled = true;
      feedback.textContent = "Saving lyrics…";
      try{
        const result = await musicApi(
          "/v1/music/tracks/"+trackId+"/lyrics/"+encodeURIComponent(language),
          {
            method:"PUT",
            headers:{"Content-Type":"application/json"},
            body:JSON.stringify({
              lyrics_text:form.elements.lyrics_text.value,
              status:form.elements.status.value,
              lines
            })
          }
        );
        feedback.textContent =
          `Lyrics saved as ${result.status} (${result.line_count} lyric lines).`;
      }catch(error){
        feedback.textContent = error.message;
      }finally{
        button.disabled = false;
      }
    });
  });


  $("#musicArtistForm")?.addEventListener("submit",async event=>{
    event.preventDefault();
    const button=event.currentTarget.querySelector('button[type="submit"]');
    const feedback=$("#musicArtistFeedback");
    button.disabled=true;
    feedback.textContent="Saving…";
    try{
      await musicApi("/v1/music/artist",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({
          artist_name:$("#musicArtistName").value.trim(),
          bio:$("#musicArtistBio").value.trim()
        })
      });
      await loadMusicData();
    }catch(error){
      feedback.textContent=error.message;
      button.disabled=false;
    }
  });

  $("#musicVideoUploadForm")?.addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget;
    const button = form.querySelector('button[type="submit"]');
    const feedback = $("#musicVideoUploadFeedback");
    const file = form.querySelector('[name="file"]').files[0];

    if (!file) return;
    if (file.size > 512 * 1024 * 1024) {
      feedback.textContent = "Video exceeds the 512 MiB limit.";
      return;
    }

    const body = new FormData();
    body.append("title", form.querySelector('[name="title"]').value.trim());
    body.append("description", form.querySelector('[name="description"]').value.trim());
    body.append("visibility", form.querySelector('[name="visibility"]').value);

    const association = form.querySelector('[name="association"]').value;
    if (association.startsWith("release:")) {
      body.append("release_id", association.slice(8));
    } else if (association.startsWith("track:")) {
      body.append("track_id", association.slice(6));
    }
    body.append("file", file);

    button.disabled = true;
    feedback.textContent = "Uploading music video…";
    try {
      await musicApi("/v1/music/videos", { method: "POST", body });
      feedback.textContent = "Uploaded. Video processing has started.";
      await loadMusicData();
    } catch (error) {
      feedback.textContent = error.message;
      button.disabled = false;
    }
  });

  $("#musicReleaseForm")?.addEventListener("submit",async event=>{
    event.preventDefault();
    const button=event.currentTarget.querySelector('button[type="submit"]');
    const feedback=$("#musicReleaseFeedback");
    button.disabled=true;
    feedback.textContent="Creating…";
    try{
      await musicApi("/v1/music/releases",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({
          title:$("#musicReleaseTitle").value.trim(),
          description:$("#musicReleaseDescription").value.trim(),
          release_type:$("#musicReleaseType").value,
          visibility:$("#musicReleaseVisibility").value,
          edition:event.currentTarget.elements.namedItem("edition").value.trim(),
          catalog_number:event.currentTarget.elements.namedItem("catalog_number").value.trim() || null,
          upc:event.currentTarget.elements.namedItem("upc").value.trim() || null,
          language_code:event.currentTarget.elements.namedItem("language_code").value.trim() || null,
          is_explicit:event.currentTarget.elements.namedItem("is_explicit").checked
        })
      });
      await loadMusicData();
    }catch(error){
      feedback.textContent=error.message;
      button.disabled=false;
    }
  });

  $$("[data-cover-release]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const button=form.querySelector('button[type="submit"]');
      const feedback=form.querySelector("[data-cover-feedback]");
      const file=form.querySelector('[name="file"]').files[0];
      if(!file) return;
      if(file.size>8*1024*1024){
        feedback.textContent="Image exceeds the 8 MiB limit.";
        return;
      }
      button.disabled=true;
      feedback.textContent="Uploading cover…";
      const body=new FormData();
      body.append("file",file);
      try{
        await musicApi("/v1/music/releases/"+form.dataset.coverRelease+"/cover",{
          method:"POST",
          body
        });
        feedback.textContent="Cover uploaded.";
        await loadMusicData();
      }catch(error){
        feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $$("[data-upload-release]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const button=form.querySelector('button[type="submit"]');
      const feedback=form.querySelector("[data-upload-feedback]");
      const file=form.querySelector('[name="file"]').files[0];
      if(!file) return;
      if(file.size>105*1024*1024){
        feedback.textContent="File exceeds the 105 MiB limit.";
        return;
      }
      button.disabled=true;
      feedback.textContent="Uploading…";
      const body=new FormData();
      body.append("title",form.querySelector('[name="title"]').value.trim());
      body.append("track_number",form.querySelector('[name="track_number"]').value);
      body.append("file",file);
      try{
        await musicApi("/v1/music/releases/"+form.dataset.uploadRelease+"/tracks",{
          method:"POST",
          body
        });
        feedback.textContent="Uploaded. Audio processing has started.";
        await loadMusicData();
      }catch(error){
        feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $$("[data-schedule-release]").forEach(form=>{
    form.addEventListener("submit",async event=>{
      event.preventDefault();
      const releaseId=form.dataset.scheduleRelease;
      const input=form.querySelector('[name="scheduled_at"]');
      const feedback=$(`[data-publish-feedback="${releaseId}"]`);
      const button=form.querySelector('button[type="submit"]');
      const scheduledDate=new Date(input.value);

      if(!input.value || !Number.isFinite(scheduledDate.getTime())){
        if(feedback) feedback.textContent="Choose a valid publication date and time.";
        return;
      }
      if(scheduledDate.getTime()<=Date.now()+60000){
        if(feedback) feedback.textContent="Choose a time at least one minute in the future.";
        return;
      }

      button.disabled=true;
      if(feedback) feedback.textContent="Scheduling release…";
      try{
        await musicApi("/v1/music/releases/"+releaseId+"/schedule",{
          method:"POST",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({scheduled_at:scheduledDate.toISOString()})
        });
        if(feedback) feedback.textContent="Release scheduled successfully.";
        await loadMusicData();
      }catch(error){
        if(feedback) feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $$("[data-music-cancel-schedule]").forEach(button=>{
    button.addEventListener("click",async()=>{
      const releaseId=button.dataset.musicCancelSchedule;
      const feedback=$(`[data-publish-feedback="${releaseId}"]`);
      if(!confirm("Cancel this scheduled release? It will return to draft and can be edited again.")) return;

      button.disabled=true;
      if(feedback) feedback.textContent="Cancelling schedule…";
      try{
        await musicApi("/v1/music/releases/"+releaseId+"/schedule",{
          method:"DELETE"
        });
        if(feedback) feedback.textContent="Schedule cancelled.";
        await loadMusicData();
      }catch(error){
        if(feedback) feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $$("[data-music-publish]").forEach(button=>{
    button.addEventListener("click",async()=>{
      const releaseId=button.dataset.musicPublish;
      const feedback=$(`[data-publish-feedback="${releaseId}"]`);
      if(!confirm("Publish this release? It must contain at least one fully processed track.")) return;

      button.disabled=true;
      if(feedback) feedback.textContent="Publishing…";

      try{
        await musicApi("/v1/music/releases/"+releaseId+"/publish",{
          method:"POST"
        });
        if(feedback) feedback.textContent="Release published successfully.";
        await loadMusicData();
      }catch(error){
        if(feedback) feedback.textContent=error.message;
        button.disabled=false;
      }
    });
  });

  $("#musicReload")?.addEventListener("click",loadMusicData);
  $$("[data-music-refresh]").forEach(button=>{
    button.addEventListener("click",async()=>{
      button.disabled=true;
      try{
        const releaseId=button.dataset.musicRefresh;
        const fresh=await musicApi("/v1/music/releases/"+releaseId+"/manage");
        const releaseCards=$$(".music-release");
        const releases=await musicApi("/v1/music/releases");
        const detailed=await Promise.all((Array.isArray(releases)?releases:[]).map(async release=>{
          try{return await musicApi("/v1/music/releases/"+release.id+"/manage")}
          catch(_){return {...release,tracks:[]}}
        }));
        const root=$("#musicContent");
        if(root && tab==="Music"){
          const artist=await musicApi("/v1/music/artist/me");
          root.innerHTML=musicArtistForm(artist)+
            `<section class="music-panel"><div class="music-section-head"><div><h2>New release</h2><p class="sub">Create a private draft to get started.</p></div></div>
            <form id="musicReleaseForm" class="music-form">
              <label>Release title<input class="search" id="musicReleaseTitle" maxlength="160" required></label>
              <label>Description<textarea class="search" id="musicReleaseDescription" maxlength="3000" rows="2"></textarea></label>
              <div class="music-upload-fields"><label>Type<select class="search" id="musicReleaseType"><option value="single">Single</option><option value="ep">EP</option><option value="album">Album</option><option value="compilation">Compilation</option></select></label><label>Visibility<select class="search" id="musicReleaseVisibility"><option value="private">Private</option><option value="unlisted">Unlisted</option><option value="public">Public</option></select></label></div>
              ${musicReleaseMetadataFields()}
<button class="primary" type="submit">Create draft release</button><span class="music-feedback" id="musicReleaseFeedback"></span>
            </form></section>
            <section class="music-panel"><div class="music-section-head"><h2>Your releases</h2><button class="soft" id="musicReload">↻ Reload</button></div>${detailed.length?detailed.map(musicReleaseCard).join(""):'<div class="empty">No releases yet.</div>'}</section>`;
          wireMusic();
        }
      }catch(error){
        alert("Could not refresh release: "+error.message);
        button.disabled=false;
      }
    });
  });
}


function formatLiveSchedule(value) {
  const date = new Date(value);
  if (!Number.isFinite(date.getTime())) return "Time not available";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short"
  }).format(date);
}

function localDateTimeInputValue(date) {
  const offset = date.getTimezoneOffset() * 60000;
  return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

function liveBroadcastCard(b, mine=false) {
  const hypeScore = Math.max(0, Number(b.hype_score) || 0);
  const trending = b.status === "live" && hypeScore >= 5;
  const scheduled = b.status === "scheduled";
  const isOwnBroadcast = authUser &&
    String(b.username || "").toLowerCase() ===
    String(authUser.username || "").toLowerCase();
  const reminderAction = scheduled && !mine && !isOwnBroadcast
    ? authUser
      ? `<button class="soft" data-live-reminder="${Number(b.id)}">${liveReminderIds.has(Number(b.id)) ? "Cancel reminder" : "Remind me"}</button>`
      : `<button class="soft" data-live-reminder-signin>Sign in for reminder</button>`
    : "";

  return `<article class="live-broadcast-card">
    <div class="live-card-top">
      <span class="live-status ${b.status==='live'?'is-live':''}">${b.status==='live'?'● LIVE':esc(String(b.status||'').toUpperCase())}</span>
      <span class="sub">${mine?'Your broadcast':'@'+esc(b.username||'creator')}</span>
    </div>
    <h3>${esc(b.title)}</h3>
    <p class="live-category-label">${esc(b.category || "Other")}</p>
    ${b.description?`<p>${esc(b.description)}</p>`:''}
    ${scheduled && b.scheduled_at
      ? `<p class="live-scheduled-time">🗓 ${esc(formatLiveSchedule(b.scheduled_at))} · your local time</p>`
      : ''}
    ${b.status==='live'?`
      <div class="live-card-hype">
        <span>✨ ${hypeScore.toLocaleString()} hype · last 5 min</span>
        ${trending?'<strong class="live-trending-label">🔥 TRENDING</strong>':''}
      </div>`:''}
    <div class="live-card-actions">
      ${b.status==='live'?`<button class="soft" data-live-watch="${Number(b.id)}" data-live-title="${esc(b.title)}">Watch</button>`:''}
      ${reminderAction}
      ${mine && scheduled ? `<button class="primary" data-live-start="${Number(b.id)}">Start now</button><button class="soft" data-live-reschedule="${Number(b.id)}" data-live-scheduled-at="${esc(b.scheduled_at || '')}">Reschedule</button><button class="soft danger-soft" data-live-cancel="${Number(b.id)}">Cancel broadcast</button>` : ''}
      ${mine && ['created','scheduled','live'].includes(b.status) ? `<button class="soft" data-live-rotate="${Number(b.id)}" data-live-scheduled="${scheduled}">Rotate key</button>` : ''}
      ${mine && ['created','live'].includes(b.status) ? `<button class="soft danger-soft" data-live-end="${Number(b.id)}">End broadcast</button>` : ''}
    </div>
  </article>`;
}


function liveTrendingCard(b, rank) {
  const hype = Math.max(0, Number(b.hype_score) || 0);
  const viewers = Math.max(0, Number(b.viewer_count) || 0);

  return `<article class="live-trending-card">
    <div class="live-trending-card-top">
      <span class="live-trending-rank">#${rank} TRENDING</span>
      <span class="live-status is-live">● LIVE</span>
    </div>
    <h3>${esc(b.title)}</h3>
    <p class="sub">@${esc(b.username || "creator")}</p>
    <div class="live-trending-stats">
      <strong>🔥 ${hype.toLocaleString()} hype</strong>
      <span>👁 ${viewers.toLocaleString()} watching</span>
    </div>
    <button class="primary" data-live-watch="${Number(b.id)}"
      data-live-title="${esc(b.title)}">Watch stream</button>
  </article>`;
}

function live() {
  const credentials = liveOneTimeCredentials ? `
    <section class="live-credentials">
      <div class="live-section-head"><div><h2>Stream credentials</h2><p class="sub">Save these now. They will not be shown again after you leave this page.</p></div><button class="soft" id="dismissLiveCredentials">Dismiss</button></div>
      <label>RTMP stream URL<textarea class="search live-secret" id="liveStreamUrl" rows="2" readonly>${esc(liveOneTimeCredentials.stream_url)}</textarea></label>
      <button class="soft" id="copyLiveUrl">Copy stream URL</button>
      <label>Stream key<input class="search live-secret" id="liveStreamKey" readonly value="${esc(liveOneTimeCredentials.stream_key)}"></label>
      <button class="soft" id="copyLiveKey">Copy stream key</button>
      <p class="sub">${liveOneTimeCredentials.scheduled
        ? "This broadcast is scheduled. Save the key securely; it becomes usable after you press Start now on your broadcast."
        : "In OBS, choose a custom streaming service. Set Server to the RTMP URL above and Stream Key to the complete key above. Keep the key private."}</p>
    </section>` : '';

  const trendingStreams = livePublic
    .filter(b => b.status === "live" && Number(b.hype_score) > 0)
    .slice()
    .sort((a, b) =>
      (Number(b.hype_score) || 0) - (Number(a.hype_score) || 0) ||
      (Number(b.viewer_count) || 0) - (Number(a.viewer_count) || 0)
    )
    .slice(0, 3);

  return `${header("Live","Watch creators or manage your own broadcast.",'<button class="soft" id="refreshLive">↻ Refresh</button>')}
    ${liveError?`<div class="note">${esc(liveError)}</div>`:''}
    ${authUser?`<section class="live-create panel-card">
      <h2>Start or schedule a broadcast</h2><p class="sub">Create one now or choose a future start time.</p>
      <form id="liveCreateForm" class="live-create-form">
        <label>Broadcast title<input class="search" name="title" maxlength="160" required placeholder="What are you streaming?"></label>
        <label>Description<textarea class="search" name="description" maxlength="3000" rows="2" placeholder="Optional description"></textarea></label>
        <label>Category
          <select class="search" name="category">
            <option>Gaming</option>
            <option>Just Chatting</option>
            <option>Music</option>
            <option>Art</option>
            <option>Education</option>
            <option>Technology</option>
            <option>Sports</option>
            <option>IRL</option>
            <option selected>Other</option>
          </select>
        </label>
        <label>Scheduled start (optional)
          <input class="search" type="datetime-local" name="scheduled_at">
        </label>
        <p class="sub">The time is interpreted in your local timezone. Leave it blank to create a broadcast now.</p>
        <div class="live-create-footer"><span id="liveCreateMessage" class="sub" role="status"></span><button class="primary" id="liveCreateSubmit" type="submit">Create broadcast</button></div>
      </form>
    </section>`:`<section class="panel-card"><h2>Want to go live?</h2><p class="sub">Sign in to create and manage broadcasts.</p><button class="primary" id="liveSignIn">Sign in</button></section>`}
    ${credentials}
    <section class="live-list-section"><h2>Your broadcasts</h2><div id="liveMineList">
      ${liveLoading?'Loading…':authUser?(liveMine.length?liveMine.map(b=>liveBroadcastCard(b,true)).join(''):'<div class="empty">You have not created a broadcast yet.</div>'):'<div class="empty">Sign in to see your broadcasts.</div>'}
    </div></section>
    <section class="live-list-section">
      <h2>Upcoming broadcasts</h2>
      <div id="liveUpcomingList">
        ${liveLoading
          ? '<div class="empty">Loading upcoming broadcasts…</div>'
          : liveUpcoming.length
            ? liveUpcoming.map(b => liveBroadcastCard(b)).join("")
            : '<div class="empty">No upcoming broadcasts scheduled.</div>'}
      </div>
    </section>
    <section class="live-trending-section">
      <div class="live-section-head">
        <div>
          <h2>🔥 Trending Live</h2>
          <p class="sub">The streams getting the most hype right now.</p>
        </div>
      </div>
      <div class="live-trending-grid" id="liveTrendingList">
        ${liveLoading
          ? '<div class="empty">Finding trending streams…</div>'
          : trendingStreams.length
            ? trendingStreams.map((b, index) => liveTrendingCard(b, index + 1)).join("")
            : '<div class="empty">No streams are trending yet. Send some hype to get things moving!</div>'}
      </div>
    </section>
    <section class="live-list-section live-discovery-section">
      <div class="live-section-head">
        <div>
          <h2>Discover live</h2>
          <p class="sub">Find streams by creator, title, description, or category.</p>
        </div>
      </div>
      <div class="live-discovery-controls">
        <label>Search broadcasts
          <input class="search" id="liveDiscoverySearch" maxlength="120"
            placeholder="Search title, description, creator…" value="${esc(liveDiscoverQuery)}">
        </label>
        <label>Category
          <select class="search" id="liveDiscoveryCategory">
            <option value="" ${liveDiscoverCategory === "" ? "selected" : ""}>All categories</option>
            ${["Gaming","Just Chatting","Music","Art","Education","Technology","Sports","IRL","Other"].map(category =>
              `<option value="${esc(category)}" ${liveDiscoverCategory === category ? "selected" : ""}>${esc(category)}</option>`
            ).join("")}
          </select>
        </label>
        <label>Sort by
          <select class="search" id="liveDiscoverySort">
            <option value="trending" ${liveDiscoverSort === "trending" ? "selected" : ""}>Trending</option>
            <option value="viewers" ${liveDiscoverSort === "viewers" ? "selected" : ""}>Most viewers</option>
            <option value="newest" ${liveDiscoverSort === "newest" ? "selected" : ""}>Newest live</option>
          </select>
        </label>
      </div>
      <p class="sub live-discovery-summary">
        ${liveDiscoverLoading ? "Searching…" :
          `${liveDiscoverTotal.toLocaleString()} live broadcast${liveDiscoverTotal === 1 ? "" : "s"} found`}
      </p>
      ${liveDiscoverError ? `<div class="note">${esc(liveDiscoverError)}</div>` : ""}
      <div id="liveDiscoveryList">
        ${liveDiscoverLoading && !liveDiscoverItems.length
          ? '<div class="empty">Loading live broadcasts…</div>'
          : liveDiscoverItems.length
            ? liveDiscoverItems.map(b => liveBroadcastCard(b)).join("")
            : '<div class="empty">No live broadcasts match your search. Try another category or search term.</div>'}
      </div>
      <div class="live-discovery-pagination">
        <button class="soft" data-live-page="${Math.max(1, liveDiscoverPage - 1)}"
          ${liveDiscoverPage <= 1 ? "disabled" : ""}>← Previous</button>
        <span class="sub">Page ${liveDiscoverPage} of ${Math.max(1, liveDiscoverPages)}</span>
        <button class="soft" data-live-page="${liveDiscoverPage + 1}"
          ${liveDiscoverPage >= liveDiscoverPages ? "disabled" : ""}>Next →</button>
      </div>
    </section>`;
}

async function liveApi(path, options={}) {
  const headers={"Accept":"application/json",...(options.headers||{})};
  if(options.body) headers["Content-Type"]="application/json";
  const response=await fetch(API_BASE + ""+path,{
    credentials:"include",cache:"no-store",...options,headers
  });
  const data=await response.json().catch(()=>({}));
  if(!response.ok) throw new Error(data.error||data.message||`Live request failed (${response.status}).`);
  return data;
}

function liveDiscoveryUrl() {
  const params = new URLSearchParams({
    page: String(liveDiscoverPage),
    per_page: "12",
    sort: liveDiscoverSort
  });
  if (liveDiscoverQuery.trim()) params.set("q", liveDiscoverQuery.trim());
  if (liveDiscoverCategory) params.set("category", liveDiscoverCategory);
  return `/v1/live/discover?${params.toString()}`;
}

async function loadLiveData(force=false) {
  if(liveLoading || (liveLoaded&&!force)) return;
  liveLoading=true;
  liveError="";
  try {
    const results=await Promise.allSettled([
      liveApi("/v1/live"),
      authUser?liveApi("/v1/live/mine"):Promise.resolve([]),
      liveApi("/v1/live/upcoming"),
      authUser?liveApi("/v1/live/reminders/mine"):Promise.resolve({broadcast_ids:[]}),
      liveApi(liveDiscoveryUrl())
    ]);
    if(results[0].status==="fulfilled") livePublic=results[0].value;
    else throw results[0].reason;
    liveMine=results[1].status==="fulfilled"?results[1].value:[];
    liveUpcoming=results[2].status==="fulfilled"?results[2].value:[];
    if(results[2].status==="rejected") {
      console.warn("Upcoming broadcasts unavailable:", results[2].reason);
    }
    liveReminderIds = new Set(
      results[3].status==="fulfilled"
        ? (results[3].value.broadcast_ids || []).map(Number)
        : []
    );
    if(results[3].status==="rejected") {
      console.warn("Livestream reminders unavailable:", results[3].reason);
    }
    if(results[4].status==="fulfilled") {
      const discovery = results[4].value;
      liveDiscoverItems = discovery.items || [];
      liveDiscoverTotal = Number(discovery.total) || 0;
      liveDiscoverPages = Number(discovery.pages) || 0;
      liveDiscoverPage = Number(discovery.page) || liveDiscoverPage;
      liveDiscoverError = "";
    } else {
      liveDiscoverError = results[4].reason?.message || "Could not load discovery results.";
      console.warn("Live discovery unavailable:", results[4].reason);
    }
  } catch(error) {
    liveError=error.message||"Could not load livestreams.";
  } finally {
    liveLoading=false;
    liveLoaded=true;
    if(tab==="Live") render();
  }
}

async function loadLiveDiscovery(resetPage=false) {
  if (resetPage) liveDiscoverPage = 1;
  const requestId = ++liveDiscoveryRequestId;
  const searchWasFocused = document.activeElement?.id === "liveDiscoverySearch";
  const selectionStart = searchWasFocused ? document.activeElement.selectionStart : null;
  const selectionEnd = searchWasFocused ? document.activeElement.selectionEnd : null;

  liveDiscoverLoading = true;
  liveDiscoverError = "";

  try {
    const result = await liveApi(liveDiscoveryUrl());
    if (requestId !== liveDiscoveryRequestId) return;

    liveDiscoverItems = result.items || [];
    liveDiscoverTotal = Number(result.total) || 0;
    liveDiscoverPages = Number(result.pages) || 0;
    liveDiscoverPage = Number(result.page) || liveDiscoverPage;
  } catch (error) {
    if (requestId === liveDiscoveryRequestId) {
      liveDiscoverError = error.message || "Could not load discovery results.";
    }
  } finally {
    if (requestId === liveDiscoveryRequestId) {
      liveDiscoverLoading = false;
      if (tab === "Live") {
        render();
        if (searchWasFocused) {
          const search = $("#liveDiscoverySearch");
          search?.focus();
          if (selectionStart !== null && selectionEnd !== null) {
            search?.setSelectionRange(selectionStart, selectionEnd);
          }
        }
      }
    }
  }
}

async function copyLiveValue(value) {
  try { await navigator.clipboard.writeText(value); }
  catch(_) { alert("Clipboard unavailable. Select the value and copy it manually."); }
}


function setLiveWatchState(active, force=false) {
  const next = Boolean(
    authUser && active && document.visibilityState === "visible"
  );
  const changed = next !== liveWatchActive;
  liveWatchActive = next;

  if (
    liveRoomSocket &&
    liveRoomSocket.readyState === WebSocket.OPEN &&
    (changed || force)
  ) {
    liveRoomSocket.send(JSON.stringify({
      type: "watch.state",
      active: next
    }));
  }
}

function stopLiveRoom() {
  if (liveWatchActive) setLiveWatchState(false, true);

  if (liveWatchVisibilityHandler) {
    document.removeEventListener("visibilitychange", liveWatchVisibilityHandler);
    liveWatchVisibilityHandler = null;
  }
  liveWatchActive = false;

  liveRoomTimers.forEach(timer => {
    clearTimeout(timer);
    clearInterval(timer);
  });
  liveRoomTimers = [];
  if (liveRoomSocket) {
    liveRoomSocket.close();
    liveRoomSocket = null;
  }
  if (liveHls) {
    liveHls.destroy();
    liveHls = null;
  }
  liveReactionBusy = false;
  if (liveChatRestrictionTimer) {
    clearTimeout(liveChatRestrictionTimer);
    liveChatRestrictionTimer = null;
  }
  livePollState = null;
  livePollVoteBusy = false;
  liveChatModeration = {
    broadcastId: 0, currentUserId: 0, canModerate: false,
    isOwner: false, protectedUserIds: new Set(), restriction: null
  };
  $("#modalContent")?.classList.remove("live-room-modal");
}

function liveMessageHtml(message) {
  return String(message || "").split(/(\s+)/).map(token => {
    const emote = liveBttvEmotes?.[token];
    if (!emote) return esc(token);
    return `<img class="live-chat-emote"
      src="https://cdn.betterttv.net/emote/${emote}/1x"
      alt="${esc(token)}" title="${esc(token)}" loading="lazy">`;
  }).join("");
}

let livePollState = null;
let livePollVoteBusy = false;

function renderLivePoll(poll) {
  const panel = $("#livePollPanel");
  const content = $("#livePollContent");
  const notice = $("#livePollNotice");
  if (!panel || !content) return;

  if (!poll || typeof poll !== "object" || !Array.isArray(poll.options)) {
    panel.hidden = true;
    content.innerHTML = "";
    livePollState = null;
    if (notice) notice.textContent = "";
    return;
  }

  const previous = livePollState;
  const alreadyVoted =
    poll.has_voted === true ||
    (previous && String(previous.id) === String(poll.id) &&
      previous.has_voted === true);

  livePollState = { ...poll, has_voted: alreadyVoted };

  const active = livePollState.status === "active";
  const canVote =
    Boolean(authUser) && active && !alreadyVoted && !livePollVoteBusy;

  const options = livePollState.options
    .map(option => ({
      id: Number(option.id),
      text: String(option.text || ""),
      votes: Math.max(0, Number(option.votes) || 0)
    }))
    .filter(option => Number.isSafeInteger(option.id) && option.id > 0);

  const totalVotes = options.reduce((sum, option) => sum + option.votes, 0);

  const optionHtml = options.map(option => {
    const percentage = totalVotes > 0
      ? Math.min(100, Math.round(option.votes / totalVotes * 100))
      : 0;

    return `
      <button type="button" class="live-poll-option"
        data-live-poll-vote="${option.id}" ${canVote ? "" : "disabled"}>
        <span class="live-poll-option-copy">
          <b>${esc(option.text)}</b>
          <small>${option.votes} vote${option.votes === 1 ? "" : "s"} · ${percentage}%</small>
        </span>
        <span class="live-poll-track"><i style="width:${percentage}%"></i></span>
      </button>`;
  }).join("");

  const helper = !active
    ? "Voting closed · Final results"
    : alreadyVoted
      ? "You have voted in this poll."
      : !authUser
        ? "Sign in to vote."
        : "Select an option to cast your vote.";

  const closeButton = active && liveChatModeration.canModerate
    ? `<button type="button" class="soft"
         data-live-poll-close="${Number(livePollState.id)}">Close poll</button>`
    : "";

  content.innerHTML = `
    <div class="live-poll-heading">
      <b>📊 ${active ? "LIVE POLL" : "POLL RESULTS"}</b>
      <span>${totalVotes} vote${totalVotes === 1 ? "" : "s"}</span>
    </div>
    <h3 class="live-poll-question">${esc(livePollState.question || "")}</h3>
    <div class="live-poll-options">${optionHtml}</div>
    <div class="live-poll-footer">
      <span class="sub">${helper}</span>
      ${closeButton}
    </div>`;

  panel.hidden = false;
}

function appendLiveChatMessage(message) {
  const list = $("#liveChatMessages");
  if (!list || !message) return;

  const messageId = Number(message.id) || 0;
  const userId = Number(message.user_id) || 0;
  const protectedTarget =
    userId === liveChatModeration.currentUserId ||
    liveChatModeration.protectedUserIds.has(userId);

  const showActions =
    liveChatModeration.canModerate &&
    messageId > 0 && userId > 0 && !protectedTarget;

  const row = document.createElement("div");
  row.className = "live-chat-message";
  row.dataset.messageId = String(messageId);
  row.innerHTML = `<div class="live-chat-message-content">
    <b>${esc(message.username || "viewer")}</b>
    <span>${liveMessageHtml(message.message)}</span>
  </div>${showActions ? `
    <div class="live-chat-mod-actions">
      <button type="button" data-live-chat-mod="delete"
        data-message-id="${messageId}" title="Remove message">Remove</button>
      <button type="button" data-live-chat-mod="timeout"
        data-user-id="${userId}" title="Timeout for 10 minutes">Timeout</button>
      <button type="button" data-live-chat-mod="ban"
        data-user-id="${userId}" title="Ban from this broadcast">Ban</button>
    </div>` : ""}`;

  list.appendChild(row);
  while (list.children.length > 100) list.firstElementChild.remove();
  list.scrollTop = list.scrollHeight;
}


function setLiveChatRestrictionState(restriction) {
  if (liveChatRestrictionTimer) {
    clearTimeout(liveChatRestrictionTimer);
    liveChatRestrictionTimer = null;
  }

  liveChatModeration.restriction = restriction || null;

  const input = $("#liveChatInput");
  const button = $("#liveChatForm button[type=submit]");
  const notice = $("#liveChatNotice");
  const kind = restriction?.restriction_type || "";
  const blocked = ["ban", "timeout", "unavailable"].includes(kind);

  if (input) input.disabled = !authUser || blocked;
  if (button) button.disabled = !authUser || blocked;

  if (kind === "timeout" && restriction?.expires_at) {
    const expiresAt = Date.parse(restriction.expires_at);
    if (Number.isFinite(expiresAt)) {
      liveChatRestrictionTimer = setTimeout(() => {
        if (liveChatModeration.restriction === restriction) {
          setLiveChatRestrictionState(null);
        }
      }, Math.max(0, expiresAt - Date.now()));
    }
  }

  if (!notice) return;

  if (kind === "ban") {
    notice.textContent = "You are banned from this live chat.";
  } else if (kind === "timeout") {
    notice.textContent = `You are timed out until ${restriction.expires_at || "the timeout expires"}.`;
  } else if (kind === "unavailable") {
    notice.textContent = "Chat restrictions could not be verified. Sending is temporarily disabled.";
  } else {
    notice.textContent = "";
  }
}

async function refreshLiveChatModerationLists() {
  const state = liveChatModeration;
  if (!state.broadcastId || !state.canModerate) return;

  const root = $("#liveChatRestrictionsList");
  const moderatorRoot = $("#liveChatModeratorsList");

  try {
    const result = await liveApi(
      `/v1/live/${state.broadcastId}/moderation/restrictions`
    );
    const items = Array.isArray(result.restrictions) ? result.restrictions : [];

    if (root) {
      root.innerHTML = items.length ? items.map(item => {
        const userId = Number(item.user_id);
        const type = item.restriction_type === "ban" ? "Banned" : "Timed out";
        return `<div class="live-chat-mod-list-item">
          <span><b>${esc(item.username)}</b> · ${type}
            <span class="sub">${esc(item.expires_at || "No expiry")}</span></span>
          <button type="button" class="soft" data-live-chat-unrestrict="${userId}">Unban / restore</button>
        </div>`;
      }).join("") : '<span class="sub">No active restrictions.</span>';
    }
  } catch (error) {
    if (root) root.textContent = error.message || "Could not load restrictions.";
  }

  if (state.isOwner && moderatorRoot) {
    try {
      const result = await liveApi(`/v1/live/${state.broadcastId}/moderators`);
      const moderators = Array.isArray(result.moderators) ? result.moderators : [];

      moderatorRoot.innerHTML = moderators.length ? moderators.map(item => `
        <div class="live-chat-mod-list-item">
          <span><b>${esc(item.username)}</b><span class="sub">Moderator</span></span>
          <button type="button" class="soft danger-soft"
            data-live-mod-remove="${Number(item.user_id)}">Remove</button>
        </div>`).join("") : '<span class="sub">No moderators appointed.</span>';

      state.protectedUserIds = new Set(
        state.isOwner
          ? [state.ownerUserId].filter(Boolean)
          : [
              state.ownerUserId,
              ...moderators.map(item => Number(item.user_id))
            ].filter(Boolean)
      );
    } catch (error) {
      moderatorRoot.textContent = error.message || "Could not load moderators.";
    }
  }
}

function initializeLiveChatModeration(payload, broadcastId) {
  const currentUserId = Number(payload.current_user_id) || 0;
  const ownerUserId = Number(payload.owner_user_id) || 0;

  liveChatModeration = {
    broadcastId: Number(broadcastId),
    slowModeSeconds: Number(payload.chat_slow_mode_seconds) || 0,
    currentUserId,
    ownerUserId,
    canModerate: payload.can_moderate === true,
    isOwner: payload.is_broadcast_owner === true,
    protectedUserIds: new Set(
      (Array.isArray(payload.protected_user_ids) ? payload.protected_user_ids : [])
        .map(Number)
        .filter(Number.isSafeInteger)
    ),
    restriction: payload.chat_restriction || null
  };

  const toggle = $("#liveChatModerationToggle");
  const moderatorTools = $("#liveChatModeratorTools");
  const slowModeTools = $("#liveChatSlowModeTools");
  const pollTools = $("#livePollTools");
  const slowModeSelect = $("#liveChatSlowModeSelect");

  if (toggle) toggle.hidden = !liveChatModeration.canModerate;
  if (moderatorTools) moderatorTools.hidden = !liveChatModeration.isOwner;
  if (slowModeTools) slowModeTools.hidden = !liveChatModeration.canModerate;
  if (pollTools) pollTools.hidden = !liveChatModeration.canModerate;
  if (slowModeSelect) {
    slowModeSelect.value = String(liveChatModeration.slowModeSeconds);
  }

  setLiveChatRestrictionState(liveChatModeration.restriction);

  if (liveChatModeration.canModerate) {
    refreshLiveChatModerationLists();
  }
}

async function loadLiveBttvEmotes() {
  if (liveBttvEmotes) return liveBttvEmotes;
  liveBttvEmotes = {};

  try {
    const response = await fetch(
      "https://api.betterttv.net/3/cached/emotes/global",
      { cache: "force-cache" }
    );
    if (!response.ok) return liveBttvEmotes;

    const emotes = await response.json();
    for (const emote of Array.isArray(emotes) ? emotes : []) {
      if (
        typeof emote.code === "string" &&
        /^[a-zA-Z0-9_]+$/.test(emote.code) &&
        typeof emote.id === "string" &&
        /^[a-fA-F0-9]+$/.test(emote.id)
      ) {
        liveBttvEmotes[emote.code] = emote.id;
      }
    }
  } catch (error) {
    console.warn("BetterTTV global emotes unavailable:", error);
  }
  return liveBttvEmotes;
}

function showLiveReaction(reaction) {
  const symbols = {
    clap: "👏", love: "❤️", wow: "😮", angry: "😡", laugh: "😂"
  };
  const overlay = $("#liveReactionFloaters");
  if (!overlay) return;

  const floater = document.createElement("span");
  floater.className = "live-reaction-floater";
  floater.textContent = symbols[reaction] || "✨";
  overlay.appendChild(floater);
  setTimeout(() => floater.remove(), 1800);
}

function updateLiveHypeTotal(total) {
  const counter = $("#liveHypeTotal");
  if (!counter) return;

  const value = Math.max(0, Number(total) || 0);
  counter.textContent = `✨ ${value.toLocaleString()} total hype`;
}

function updateLiveCreatorStreak(current, best) {
  const element = $("#liveCreatorStreak");
  if (!element) return;

  const streak = Math.max(0, Number(current) || 0);
  const record = Math.max(streak, Number(best) || 0);

  element.textContent =
    `🔥 ${streak} stream${streak === 1 ? "" : "s"} · best ${record}`;
}

function watchLiveBroadcast(id, title) {
  stopLiveRoom();

  const url = `${API_BASE}/v1/live/${encodeURIComponent(id)}/master.m3u8`;
  const signedIn = !!authUser;

  modal(`<button class="modal-close" id="closeLivePlayer" aria-label="Close">×</button>
    <div class="live-room-heading">
      <h2>${esc(title || "Live broadcast")}</h2>
      <p class="sub"><span class="live-status is-live">● LIVE</span>
      <span id="liveViewerCount">Checking viewers…</span>
      <span id="liveHypeTotal">✨ 0 total hype</span></p>
    </div>

    <div class="live-room-layout">
      <section class="live-room-main">
        <div class="live-quality-row">
          <label for="liveQualitySelect">Playback quality</label>
          <select id="liveQualitySelect" class="search" aria-label="Playback quality">
            <option value="auto">Auto</option>
          </select>
        </div>
        <div class="live-video-wrap">
          <video id="liveVideoPlayer" class="live-video" controls autoplay playsinline></video>
          <div id="liveReactionFloaters" class="live-reaction-floaters" aria-live="polite"></div>
        </div>

        <div class="live-hype-toolbar">
          ${signedIn
            ? `<button class="soft" id="liveHypeToggle" aria-pressed="false">✨ Show hype overlay</button>
               <span class="sub" id="liveHypeStatus">Reactions are off</span>`
            : `<button class="soft" id="liveHypeSignIn">Sign in to use hype reactions</button>`}
          <span class="sub" id="livePointsBalance">
            ${signedIn ? "Loading activity points…" : "Sign in to earn activity points"}
          </span>
          <span class="sub" id="liveCreatorStreak">
            ${signedIn ? "🔥 Loading creator streak…" : "Sign in to track creator streaks"}
          </span>
        </div>

        <div id="liveHypeControls" class="live-hype-controls" hidden>
          <button class="soft" data-live-reaction="clap">👏 Clap</button>
          <button class="soft" data-live-reaction="love">❤️ Love</button>
          <button class="soft" data-live-reaction="wow">😮 Wow</button>
          <button class="soft" data-live-reaction="angry">😡 Angry</button>
          <button class="soft" data-live-reaction="laugh">😂 Laugh</button>
        </div>
        <section class="live-rewards-panel" id="liveRewardsPanel">
          <div class="live-rewards-heading">
            <div>
              <h3>Streamer rewards</h3>
              <p class="sub">Use your activity points to redeem rewards from the streamer.</p>
            </div>
          </div>
          <div id="liveRewardsList" class="live-rewards-grid">
            <p class="sub">Loading rewards…</p>
          </div>
          <div id="liveRewardOwnerTools"></div>
          <p class="sub" id="liveRewardsNotice" role="status" aria-live="polite"></p>
        </section>

        <p class="sub" id="livePlayerNote">
          If the stream just started, playback may take a few seconds.
        </p>
      </section>

      <aside class="live-room-chat">
        <div class="live-chat-heading">
          <b>Live chat</b>
          <div class="live-chat-heading-actions">
            <span class="sub">BetterTTV global emotes</span>
            <button type="button" class="soft" id="liveChatModerationToggle"
              hidden aria-expanded="false">Moderation</button>
          </div>
        </div>
        <section id="livePollPanel" class="live-poll-panel" hidden
          aria-live="polite">
          <div id="livePollContent"></div>
          <p id="livePollNotice" class="sub" role="status"></p>
        </section>
        <section id="liveChatModerationPanel" class="live-chat-mod-panel" hidden>
          <div id="liveChatSlowModeTools" hidden>
            <b>Chat slow mode</b>
            <div class="live-chat-mod-form">
              <select id="liveChatSlowModeSelect" class="search"
                aria-label="Chat slow mode">
                <option value="0">Off</option>
                <option value="3">3 seconds</option>
                <option value="5">5 seconds</option>
                <option value="10">10 seconds</option>
                <option value="30">30 seconds</option>
                <option value="60">60 seconds</option>
              </select>
              <button type="button" class="soft" id="liveChatSlowModeSave">Save</button>
            </div>
          </div>
          <div id="livePollTools" hidden>
            <b>Create a live poll</b>
            <form id="livePollCreateForm" class="live-poll-create-form">
              <input id="livePollQuestion" class="search"
                maxlength="200" placeholder="Poll question" required>
              <div class="live-poll-create-options">
                <input id="livePollOption1" class="search"
                  maxlength="100" placeholder="Option 1" required>
                <input id="livePollOption2" class="search"
                  maxlength="100" placeholder="Option 2" required>
                <input id="livePollOption3" class="search"
                  maxlength="100" placeholder="Option 3 (optional)">
                <input id="livePollOption4" class="search"
                  maxlength="100" placeholder="Option 4 (optional)">
                <input id="livePollOption5" class="search"
                  maxlength="100" placeholder="Option 5 (optional)">
                <input id="livePollOption6" class="search"
                  maxlength="100" placeholder="Option 6 (optional)">
              </div>
              <button class="soft" type="submit">Create poll</button>
            </form>
            <p id="livePollModerationNotice" class="sub" role="status"></p>
          </div>
          <div id="liveChatModeratorTools" hidden>
            <b>Manage moderators</b>
            <form id="liveChatAddModeratorForm" class="live-chat-mod-form">
              <input id="liveChatModeratorUsername" class="search"
                maxlength="32" placeholder="Username to appoint" required>
              <button class="soft" type="submit">Add</button>
            </form>
            <div id="liveChatModeratorsList" class="live-chat-mod-list"></div>
          </div>
          <div>
            <b>Timed out and banned viewers</b>
            <div id="liveChatRestrictionsList" class="live-chat-mod-list">
              <span class="sub">No restrictions loaded.</span>
            </div>
          </div>
          <p id="liveChatModerationNotice" class="sub" role="status"></p>
        </section>
        <div id="liveChatMessages" class="live-chat-messages" aria-live="polite">
          <div class="sub">Connecting to chat…</div>
        </div>
        <form id="liveChatForm" class="live-chat-form">
          <input id="liveChatInput" class="search" maxlength="500"
            placeholder="${signedIn ? "Send a message…" : "Sign in to chat"}"
            ${signedIn ? "" : "disabled"} autocomplete="off">
          <button class="primary" type="submit" ${signedIn ? "" : "disabled"}>Send</button>
        </form>
        ${signedIn ? "" :
          '<button class="soft live-chat-signin" id="liveChatSignIn">Sign in to join the chat</button>'}
        <p id="liveChatNotice" class="sub" role="status"></p>
      </aside>
    </div>`);

  $("#modalContent").classList.add("live-room-modal");

  const video = $("#liveVideoPlayer");
  const playerNote = $("#livePlayerNote");
  const playerStatus = message => {
    if (playerNote) playerNote.textContent = message;
  };

  let liveWaitingSince = 0;
  let liveNetworkRecoveryAttempts = 0;
  let liveMediaRecoveryAttempts = 0;
  let liveRecoveryTimer = null;
  let liveRecoveryPending = false;

  const clearLiveRecoveryTimer = () => {
    if (liveRecoveryTimer !== null) {
      clearTimeout(liveRecoveryTimer);
      liveRoomTimers = liveRoomTimers.filter(
        timer => timer !== liveRecoveryTimer
      );
      liveRecoveryTimer = null;
    }
    liveRecoveryPending = false;
  };

  const requestLiveRecovery = kind => {
    const targetHls = liveHls;
    if (!targetHls || liveRecoveryPending) return;

    const isNetwork = kind === "network";
    const attempts = isNetwork
      ? liveNetworkRecoveryAttempts
      : liveMediaRecoveryAttempts;
    const limit = isNetwork ? 3 : 2;

    if (attempts >= limit) {
      playerStatus(
        "Live stream recovery limit reached. The broadcast may have ended or the connection may be unavailable."
      );
      return;
    }

    const attempt = isNetwork
      ? ++liveNetworkRecoveryAttempts
      : ++liveMediaRecoveryAttempts;

    const delays = isNetwork
      ? [1000, 3000, 6000]
      : [750, 1750];

    playerStatus(
      isNetwork
        ? `Live connection interrupted. Reconnecting (${attempt}/${limit})…`
        : `Recovering live video (${attempt}/${limit})…`
    );

    liveRecoveryPending = true;

    const timer = setTimeout(() => {
      liveRoomTimers = liveRoomTimers.filter(item => item !== timer);
      if (liveRecoveryTimer === timer) liveRecoveryTimer = null;
      liveRecoveryPending = false;

      if (liveHls !== targetHls) return;

      try {
        if (isNetwork) {
          targetHls.startLoad();
        } else {
          targetHls.recoverMediaError();
        }
      } catch (error) {
        console.warn("Live HLS recovery failed:", error);
        playerStatus(
          "Could not restart live playback. The broadcast may have ended."
        );
      }
    }, delays[attempt - 1]);

    liveRecoveryTimer = timer;
    liveRoomTimers.push(timer);
  };

  const markLiveVideoWaiting = () => {
    if (
      liveHls &&
      !video.paused &&
      !video.ended &&
      !liveWaitingSince
    ) {
      liveWaitingSince = Date.now();
    }
  };

  const resetLiveVideoRecovery = () => {
    liveWaitingSince = 0;
    clearLiveRecoveryTimer();
    liveNetworkRecoveryAttempts = 0;
    liveMediaRecoveryAttempts = 0;
  };

  video.addEventListener("waiting", markLiveVideoWaiting);
  video.addEventListener("stalled", markLiveVideoWaiting);
  video.addEventListener("playing", resetLiveVideoRecovery);

  const livePlaybackWatchdog = setInterval(() => {
    if (
      !liveHls ||
      video.paused ||
      video.ended ||
      !liveWaitingSince
    ) {
      return;
    }

    if (Date.now() - liveWaitingSince >= 12000) {
      liveWaitingSince = Date.now();
      requestLiveRecovery("network");
    }
  }, 5000);

  liveRoomTimers.push(livePlaybackWatchdog);

  let currentLivePoints = null;
  let liveRewardsIsOwner = false;
  let liveRewards = [];
  let liveRewardOwnerToolsRendered = false;
  let loadingRedemptions = false;

  const rewardsPath = `/v1/live/${encodeURIComponent(id)}/rewards`;
  const rewardsPanel = $("#liveRewardsPanel");

  const setRewardNotice = message => {
    const notice = $("#liveRewardsNotice");
    if (notice) notice.textContent = message || "";
  };

  const updateLivePointsBalance = (value, earned = 0) => {
    currentLivePoints = Math.max(0, Number(value) || 0);
    const balance = $("#livePointsBalance");
    if (!balance) return;

    balance.textContent =
      `Activity points: ${currentLivePoints.toLocaleString()}` +
      ((Number(earned) || 0) > 0
        ? ` · +${Number(earned).toLocaleString()} earned!`
        : "") +
      " · 1 point per 5 min watched";
  };

  const renderLiveRewards = () => {
    const list = $("#liveRewardsList");
    if (!list) return;

    if (!liveRewards.length) {
      list.innerHTML = `<p class="sub">${
        liveRewardsIsOwner
          ? "You haven't created any rewards yet. Add your first custom reward below."
          : "The streamer hasn't added any rewards yet."
      }</p>`;
      return;
    }

    list.innerHTML = liveRewards.map(reward => {
      const rewardId = esc(String(reward.id));
      const title = esc(reward.title || "Untitled reward");
      const description = esc(reward.description || "");
      const cost = Math.max(0, Number(reward.cost) || 0);
      const enabled = reward.enabled !== false;

      let action = "";
      if (liveRewardsIsOwner) {
        action = enabled
          ? `<button class="soft" type="button" data-live-deactivate="${rewardId}">Deactivate</button>`
          : `<span class="sub live-reward-inactive">Inactive</span>`;
      } else if (!enabled) {
        action = `<span class="sub live-reward-inactive">Unavailable</span>`;
      } else if (!signedIn) {
        action = `<button class="soft" type="button" data-live-reward-signin>Sign in to redeem</button>`;
      } else {
        action = `<button class="primary" type="button" data-live-redeem="${rewardId}">Redeem · ${cost.toLocaleString()} pts</button>`;
      }

      return `
        <article class="live-reward-card">
          <div class="live-reward-card-copy">
            <h4>${title}</h4>
            ${description ? `<p>${description}</p>` : ""}
            <span class="sub">${cost.toLocaleString()} activity points</span>
          </div>
          <div class="live-reward-card-action">${action}</div>
        </article>`;
    }).join("");
  };

  const loadLiveRewardRedemptions = async () => {
    if (!liveRewardsIsOwner || loadingRedemptions) return;

    const list = $("#liveRewardRedemptionsList");
    if (!list) return;

    loadingRedemptions = true;
    try {
      const result = await liveApi(`${rewardsPath}/redemptions`);
      const redemptions = Array.isArray(result.redemptions)
        ? result.redemptions
        : [];

      if (!redemptions.length) {
        list.innerHTML = '<p class="sub">No viewer requests yet.</p>';
        return;
      }

      list.innerHTML = redemptions.map(item => {
        const redemptionId = esc(String(item.id));
        const title = esc(item.title || "Reward");
        const username = esc(item.username || "Viewer");
        const points = Math.max(0, Number(item.points_spent) || 0);
        const status = String(item.status || "pending");
        const created = item.created_at
          ? new Date(item.created_at).toLocaleString()
          : "";

        const fulfillButton = ["pending", "accepted"].includes(status)
          ? `<button class="primary" type="button" data-live-fulfill="${redemptionId}">Mark fulfilled</button>`
          : "";

        return `
          <article class="live-reward-redemption">
            <div>
              <b>${title}</b>
              <span class="sub">by ${username} · ${points.toLocaleString()} points</span>
              <span class="sub">${esc(status)}${created ? ` · ${esc(created)}` : ""}</span>
            </div>
            ${fulfillButton}
          </article>`;
      }).join("");
    } catch (error) {
      list.textContent = error.message || "Could not load viewer requests.";
    } finally {
      loadingRedemptions = false;
    }
  };

  const renderLiveRewardOwnerTools = () => {
    const area = $("#liveRewardOwnerTools");
    if (!area || !liveRewardsIsOwner || liveRewardOwnerToolsRendered) return;

    liveRewardOwnerToolsRendered = true;
    area.innerHTML = `
      <section class="live-reward-creator">
        <h4>Create a custom reward</h4>
        <p class="sub">Choose your own title, description, point cost, and cooldown.</p>
        <div class="live-reward-templates">
          <span class="sub">Optional examples:</span>
          <button class="soft" type="button" data-reward-template="posture">🪑 Sit up straight! · 50 pts</button>
          <button class="soft" type="button" data-reward-template="song">🎵 Choose the next song · 150 pts</button>
          <button class="soft" type="button" data-reward-template="challenge">🎭 Do a random challenge · 250 pts</button>
        </div>
        <form id="liveRewardCreateForm" class="live-reward-form">
          <label>
            Reward title
            <input id="liveRewardTitle" class="search" maxlength="100" required placeholder="Name your reward">
          </label>
          <label>
            Description
            <textarea id="liveRewardDescription" class="search" maxlength="240" rows="2" placeholder="Tell viewers what they'll get"></textarea>
          </label>
          <div class="live-reward-form-row">
            <label>
              Point cost
              <input id="liveRewardCost" class="search" type="number" min="1" max="1000000" step="1" required placeholder="e.g. 100">
            </label>
            <label>
              Cooldown (seconds)
              <input id="liveRewardCooldown" class="search" type="number" min="0" max="86400" step="1" value="0" required>
            </label>
          </div>
          <button class="primary" type="submit">Create reward</button>
        </form>
      </section>
      <section class="live-reward-requests">
        <h4>Viewer redemption requests</h4>
        <div id="liveRewardRedemptionsList">
          <p class="sub">Loading requests…</p>
        </div>
      </section>`;

    const form = $("#liveRewardCreateForm");
    form?.addEventListener("submit", async event => {
      event.preventDefault();

      const title = $("#liveRewardTitle")?.value.trim() || "";
      const description = $("#liveRewardDescription")?.value.trim() || "";
      const cost = Number($("#liveRewardCost")?.value);
      const cooldownSeconds = Number($("#liveRewardCooldown")?.value);
      const submit = form.querySelector('button[type="submit"]');

      if (!title || !Number.isInteger(cost) || cost < 1 ||
          !Number.isInteger(cooldownSeconds) ||
          cooldownSeconds < 0 || cooldownSeconds > 86400) {
        setRewardNotice("Enter a title, a whole-number point cost, and a valid cooldown.");
        return;
      }

      if (submit) {
        submit.disabled = true;
        submit.textContent = "Creating…";
      }

      try {
        await liveApi(rewardsPath, {
          method: "POST",
          body: JSON.stringify({
            title,
            description,
            cost,
            cooldown_seconds: cooldownSeconds
          })
        });

        form.reset();
        const cooldown = $("#liveRewardCooldown");
        if (cooldown) cooldown.value = "0";
        setRewardNotice("Your reward has been created.");
        await loadLiveRewards();
      } catch (error) {
        setRewardNotice(error.message || "Could not create reward.");
      } finally {
        if (submit?.isConnected) {
          submit.disabled = false;
          submit.textContent = "Create reward";
        }
      }
    });
  };

  const loadLiveRewards = async () => {
    const list = $("#liveRewardsList");
    if (list) list.innerHTML = '<p class="sub">Loading rewards…</p>';

    try {
      const result = await liveApi(rewardsPath);
      liveRewardsIsOwner = result.is_owner === true;
      liveRewards = Array.isArray(result.rewards) ? result.rewards : [];

      renderLiveRewards();
      renderLiveRewardOwnerTools();

      if (liveRewardsIsOwner) {
        await loadLiveRewardRedemptions();
      }
    } catch (error) {
      if (list) list.textContent = error.message || "Could not load streamer rewards.";
    }
  };

  rewardsPanel?.addEventListener("click", async event => {
    const button = event.target instanceof Element
      ? event.target.closest("button")
      : null;
    if (!button || button.disabled) return;

    const template = button.dataset.rewardTemplate;
    if (template) {
      const examples = {
        posture: {
          title: "🪑 Sit up straight!",
          description: "A friendly reminder to check your posture.",
          cost: 50
        },
        song: {
          title: "🎵 Choose the next song",
          description: "Choose what plays next in the stream.",
          cost: 150
        },
        challenge: {
          title: "🎭 Do a random challenge",
          description: "Pick a fun, stream-safe challenge.",
          cost: 250
        }
      };
      const example = examples[template];
      if (!example) return;

      $("#liveRewardTitle").value = example.title;
      $("#liveRewardDescription").value = example.description;
      $("#liveRewardCost").value = String(example.cost);
      $("#liveRewardTitle").focus();
      setRewardNotice("Example loaded into the editor. Review it and create the reward when ready.");
      return;
    }

    if (button.hasAttribute("data-live-reward-signin")) {
      showAuthModal("login");
      return;
    }

    if (button.dataset.liveRedeem) {
      if (!authUser) {
        showAuthModal("login");
        return;
      }

      button.disabled = true;
      try {
        const result = await liveApi(
          `${rewardsPath}/${encodeURIComponent(button.dataset.liveRedeem)}/redeem`,
          { method: "POST" }
        );
        if (result.balance !== undefined) {
          updateLivePointsBalance(result.balance);
        }
        setRewardNotice(result.message || "Your redemption request has been sent.");
        await loadLiveRewards();
      } catch (error) {
        setRewardNotice(error.message || "Could not redeem this reward.");
      } finally {
        if (button.isConnected) button.disabled = false;
      }
      return;
    }

    if (button.dataset.liveDeactivate) {
      button.disabled = true;
      try {
        await liveApi(
          `${rewardsPath}/${encodeURIComponent(button.dataset.liveDeactivate)}/deactivate`,
          { method: "POST" }
        );
        setRewardNotice("Reward deactivated.");
        await loadLiveRewards();
      } catch (error) {
        setRewardNotice(error.message || "Could not deactivate this reward.");
      } finally {
        if (button.isConnected) button.disabled = false;
      }
      return;
    }

    if (button.dataset.liveFulfill) {
      button.disabled = true;
      try {
        await liveApi(
          `${rewardsPath}/redemptions/${encodeURIComponent(button.dataset.liveFulfill)}/fulfill`,
          { method: "POST" }
        );
        setRewardNotice("Redemption marked as fulfilled.");
        await loadLiveRewardRedemptions();
      } catch (error) {
        setRewardNotice(error.message || "Could not update this redemption.");
      } finally {
        if (button.isConnected) button.disabled = false;
      }
    }
  });

  ["loadstart", "loadedmetadata", "canplay", "playing", "pause", "ended", "waiting", "stalled", "error"]
    .forEach(eventName => {
      video.addEventListener(eventName, () => {
        const messages = {
          loadstart: "Video loading…",
          loadedmetadata: `Video metadata loaded (${video.videoWidth}×${video.videoHeight}).`,
          canplay: "Video data received. Ready to play.",
          playing: "Live video is playing.",
          pause: "Playback paused.",
          ended: "Playback ended.",
          waiting: "Buffering live video…",
          stalled: "Video download stalled. Waiting for media…",
          error: `Video element error: ${video.error?.message || video.error?.code || "unknown error"}`
        };
        playerStatus(messages[eventName]);

        if (eventName === "playing") {
          setLiveWatchState(true);
        } else if (["pause", "ended", "waiting", "stalled", "error"].includes(eventName)) {
          setLiveWatchState(false);
        }
      });
    });

  liveWatchVisibilityHandler = () => {
    setLiveWatchState(
      !document.hidden && !video.paused && video.readyState >= 2,
      true
    );
  };
  document.addEventListener("visibilitychange", liveWatchVisibilityHandler);

  if (window.Hls && Hls.isSupported()) {
    playerStatus("HLS.js supported. Connecting to stream…");

    liveHls = new Hls({
      xhrSetup: xhr => {
        xhr.withCredentials = true;
      }
    });

    liveHls.on(Hls.Events.MEDIA_ATTACHED, () => {
      playerStatus("Video element attached. Loading stream manifest…");
    });

    liveHls.on(Hls.Events.MANIFEST_LOADING, () => {
      playerStatus("Requesting stream manifest…");
    });

    liveHls.on(Hls.Events.MANIFEST_LOADED, () => {
      playerStatus("Master manifest received. Loading quality levels…");
    });

    liveHls.on(Hls.Events.MANIFEST_PARSED, () => {
      const qualitySelect = $("#liveQualitySelect");
      if (qualitySelect) {
        qualitySelect.innerHTML = '<option value="auto">Auto</option>';

        liveHls.levels.forEach((level, index) => {
          const option = document.createElement("option");
          option.value = String(index);
          const height = Number(level.height) || 0;
          option.textContent = height > 0
            ? `${height}p`
            : (Number(level.bitrate) > 1500000 ? "Original" : `Quality ${index + 1}`);
          qualitySelect.appendChild(option);
        });

        qualitySelect.value = "auto";
      }

      liveHls.currentLevel = -1;
      playerStatus(`Manifest parsed. ${liveHls.levels.length} quality level(s). Waiting for video…`);
      video.play().catch(() => {
        playerStatus("Stream loaded. Press Play to start video.");
      });
    });

    liveHls.on(Hls.Events.LEVEL_LOADED, (_event, data) => {
      playerStatus(`Quality playlist loaded (level ${data.level}). Waiting for media segments…`);
    });

    liveHls.on(Hls.Events.FRAG_LOADED, (_event, data) => {
      playerStatus(`Video segment received (${data.frag?.duration?.toFixed(1) || "?"} seconds). Starting playback…`);
    });

    liveHls.on(Hls.Events.ERROR, (_event, data) => {
      const status = data.response?.code ? ` HTTP ${data.response.code}` : "";
      const detail = data.details || data.type || "unknown error";
      const message = `HLS ${data.type || "error"}: ${detail}${status}`;

      if (!data.fatal) {
        playerStatus(message);
        return;
      }

      if (data.type === Hls.ErrorTypes.NETWORK_ERROR) {
        requestLiveRecovery("network");
        return;
      }

      if (data.type === Hls.ErrorTypes.MEDIA_ERROR) {
        requestLiveRecovery("media");
        return;
      }

      playerStatus(
        `FATAL: ${message}. The broadcast may have ended; try reopening the stream.`
      );
    });

    const qualitySelect = $("#liveQualitySelect");
    qualitySelect?.addEventListener("change", () => {
      if (!liveHls) return;
      liveHls.currentLevel = qualitySelect.value === "auto"
        ? -1
        : Number(qualitySelect.value);
      playerStatus(qualitySelect.value === "auto"
        ? "Switching to automatic quality…"
        : `Switching to ${qualitySelect.selectedOptions[0]?.textContent || "selected quality"}…`);
    });

    liveHls.attachMedia(video);
    liveHls.loadSource(url);
  } else if (video.canPlayType("application/vnd.apple.mpegurl")) {
    playerStatus("Using native browser HLS playback…");
    video.src = url;
  } else {
    playerStatus("This browser does not support HLS playback.");
  }

  try {
    liveRoomSocket = new WebSocket(
      `${API_WS_BASE}/v1/live/${encodeURIComponent(id)}/ws`
    );

    liveRoomSocket.addEventListener("open", () => {
      setLiveWatchState(
        !document.hidden && !video.paused && video.readyState >= 2,
        true
      );
    });

    liveRoomSocket.addEventListener("message", event => {
      let payload;
      try { payload = JSON.parse(event.data); } catch (_) { return; }

      if (payload.type === "chat.history") {
        updateLiveHypeTotal(payload.total_hype);
        updateLiveCreatorStreak(
          payload.creator_streak,
          payload.creator_best_streak
        );
        initializeLiveChatModeration(payload, id);
        renderLivePoll(payload.poll);
        const list = $("#liveChatMessages");
        if (list) list.innerHTML = "";
        (Array.isArray(payload.messages) ? payload.messages : [])
          .forEach(appendLiveChatMessage);
      } else if (payload.type === "live.poll.updated") {
        renderLivePoll(payload.poll);
      } else if (payload.type === "chat.slow_mode.updated") {
        const seconds = Number(payload.seconds);
        if ([0, 3, 5, 10, 30, 60].includes(seconds)) {
          liveChatModeration.slowModeSeconds = seconds;
          const select = $("#liveChatSlowModeSelect");
          if (select) select.value = String(seconds);
          const notice = $("#liveChatModerationNotice");
          if (notice) {
            notice.textContent = seconds === 0
              ? "Slow mode disabled."
              : `Slow mode set to ${seconds} seconds.`;
          }
        }
      } else if (payload.type === "chat.message") {
        appendLiveChatMessage(payload.message);
      } else if (payload.type === "chat.message.deleted") {
        $(`#liveChatMessages [data-message-id="${Number(payload.message_id)}"]`)?.remove();
      } else if (payload.type === "chat.moderator.updated") {
        const userId = Number(payload.user_id);
        if (userId > 0) {
          if (liveChatModeration.isOwner) {
            liveChatModeration.protectedUserIds.delete(userId);
          } else if (payload.is_moderator) {
            liveChatModeration.protectedUserIds.add(userId);
          } else {
            liveChatModeration.protectedUserIds.delete(userId);
          }

          if (userId === liveChatModeration.currentUserId) {
            liveChatModeration.canModerate =
              liveChatModeration.isOwner || payload.is_moderator === true;
            const pollTools = $("#livePollTools");
            if (pollTools) pollTools.hidden = !liveChatModeration.canModerate;
            renderLivePoll(livePollState);
            const toggle = $("#liveChatModerationToggle");
            if (toggle) toggle.hidden = !liveChatModeration.canModerate;
          }
          refreshLiveChatModerationLists();
        }
      } else if (payload.type === "chat.user.restricted") {
        if (Number(payload.user_id) === liveChatModeration.currentUserId) {
          setLiveChatRestrictionState({
            restriction_type: payload.restriction_type,
            expires_at: payload.expires_at
          });
        }
        if (liveChatModeration.canModerate) refreshLiveChatModerationLists();
      } else if (payload.type === "chat.user.unrestricted") {
        if (Number(payload.user_id) === liveChatModeration.currentUserId) {
          setLiveChatRestrictionState(null);
        }
        if (liveChatModeration.canModerate) refreshLiveChatModerationLists();
      } else if (payload.type === "live.reaction") {
        updateLiveHypeTotal(payload.total_hype);

        // The hype overlay is opt-in for each signed-in viewer.
        const controls = $("#liveHypeControls");
        if (controls && !controls.hidden) {
          showLiveReaction(payload.reaction);
        }
      } else if (payload.type === "points.balance") {
        updateLivePointsBalance(payload.balance, payload.earned);
        updateLiveCreatorStreak(
          payload.creator_streak,
          payload.creator_best_streak
        );
      } else if (payload.type === "live.reward.redeemed") {
        if (liveRewardsIsOwner) {
          const username = payload.username || "A viewer";
          const rewardTitle = payload.reward_title || "a reward";
          setRewardNotice(`${username} redeemed "${rewardTitle}".`);
          loadLiveRewardRedemptions();
        }
      } else if (payload.type === "chat.error") {
        const notice = $("#liveChatNotice");
        if (notice) notice.textContent = payload.message || "Could not send message.";
      }
    });

    liveRoomSocket.addEventListener("close", () => {
      const notice = $("#liveChatNotice");
      if (notice && $("#modalContent")?.classList.contains("live-room-modal")) {
        notice.textContent = "Chat disconnected. Reopen the player to reconnect.";
      }
    });

    liveRoomSocket.addEventListener("error", () => {
      const notice = $("#liveChatNotice");
      if (notice) notice.textContent = "Could not connect to live chat.";
    });
  } catch (_) {
    $("#liveChatNotice").textContent = "Could not connect to live chat.";
  }


  $("#liveChatModerationToggle")?.addEventListener("click", () => {
    const panel = $("#liveChatModerationPanel");
    const button = $("#liveChatModerationToggle");
    if (!panel || !button) return;
    panel.hidden = !panel.hidden;
    button.setAttribute("aria-expanded", String(!panel.hidden));
    if (!panel.hidden) refreshLiveChatModerationLists();
  });



  $("#livePollCreateForm")?.addEventListener("submit", async event => {
    event.preventDefault();
    if (!liveChatModeration.canModerate) return;

    const form = event.currentTarget;
    const button = form.querySelector('button[type="submit"]');
    const notice = $("#livePollModerationNotice");
    const question = $("#livePollQuestion")?.value.trim() || "";
    const options = [1, 2, 3, 4, 5, 6]
      .map(index => $(`#livePollOption${index}`)?.value.trim() || "")
      .filter(Boolean);

    if (options.length < 2) {
      if (notice) notice.textContent = "Enter at least two poll options.";
      return;
    }

    if (button) button.disabled = true;
    try {
      const result = await liveApi(
        `/v1/live/${liveChatModeration.broadcastId}/polls`,
        {
          method: "POST",
          body: JSON.stringify({ question, options })
        }
      );
      renderLivePoll(result.poll);
      form.reset();
      if (notice) notice.textContent = "Poll created.";
    } catch (error) {
      if (notice) notice.textContent = error.message || "Could not create poll.";
    } finally {
      if (button) button.disabled = false;
    }
  });

  $("#livePollContent")?.addEventListener("click", async event => {
    const voteButton = event.target.closest("[data-live-poll-vote]");
    const closeButton = event.target.closest("[data-live-poll-close]");

    if (voteButton) {
      if (
        !authUser || !livePollState ||
        livePollState.status !== "active" ||
        livePollState.has_voted || livePollVoteBusy
      ) return;

      const optionId = Number(voteButton.dataset.livePollVote);
      if (!Number.isSafeInteger(optionId) || optionId <= 0) return;

      livePollVoteBusy = true;
      renderLivePoll(livePollState);

      try {
        const result = await liveApi(
          `/v1/live/${liveChatModeration.broadcastId}/polls/${livePollState.id}/vote`,
          {
            method: "POST",
            body: JSON.stringify({ option_id: optionId })
          }
        );
        renderLivePoll(result.poll);
        const notice = $("#livePollNotice");
        if (notice) notice.textContent = "Your vote was submitted.";
      } catch (error) {
        const notice = $("#livePollNotice");
        if (notice) notice.textContent = error.message || "Could not submit vote.";
      } finally {
        livePollVoteBusy = false;
        renderLivePoll(livePollState);
      }
      return;
    }

    if (closeButton) {
      if (!liveChatModeration.canModerate) return;

      const pollId = Number(closeButton.dataset.livePollClose);
      if (!Number.isSafeInteger(pollId) || pollId <= 0) return;
      if (!confirm("Close this poll and show its final results?")) return;

      closeButton.disabled = true;
      const notice = $("#livePollModerationNotice");
      try {
        const result = await liveApi(
          `/v1/live/${liveChatModeration.broadcastId}/polls/${pollId}/close`,
          { method: "POST" }
        );
        renderLivePoll(result.poll);
        if (notice) notice.textContent = "Poll closed.";
      } catch (error) {
        if (notice) notice.textContent = error.message || "Could not close poll.";
        renderLivePoll(livePollState);
      }
    }
  });

  $("#liveChatSlowModeSave")?.addEventListener("click", async () => {
    if (!liveChatModeration.canModerate) return;

    const select = $("#liveChatSlowModeSelect");
    const button = $("#liveChatSlowModeSave");
    const notice = $("#liveChatModerationNotice");
    const seconds = Number(select?.value);

    if (![0, 3, 5, 10, 30, 60].includes(seconds)) return;

    button.disabled = true;
    try {
      await liveApi(
        `/v1/live/${liveChatModeration.broadcastId}/chat/slow-mode`,
        {
          method: "POST",
          body: JSON.stringify({ seconds })
        }
      );
      liveChatModeration.slowModeSeconds = seconds;
      if (notice) {
        notice.textContent = seconds === 0
          ? "Slow mode disabled."
          : `Slow mode set to ${seconds} seconds.`;
      }
    } catch (error) {
      if (notice) notice.textContent = error.message || "Could not update slow mode.";
    } finally {
      button.disabled = false;
    }
  });

  $("#liveChatAddModeratorForm")?.addEventListener("submit", async event => {
    event.preventDefault();
    if (!liveChatModeration.isOwner) return;

    const input = $("#liveChatModeratorUsername");
    const notice = $("#liveChatModerationNotice");
    const username = input?.value.trim() || "";
    if (!username) return;

    try {
      await liveApi(
        `/v1/live/${liveChatModeration.broadcastId}/moderators`,
        { method: "POST", body: JSON.stringify({ username }) }
      );
      if (input) input.value = "";
      if (notice) notice.textContent = "Moderator appointed.";
      refreshLiveChatModerationLists();
    } catch (error) {
      if (notice) notice.textContent = error.message || "Could not add moderator.";
    }
  });

  $("#liveChatMessages")?.addEventListener("click", async event => {
    const button = event.target.closest("[data-live-chat-mod]");
    if (!button || !liveChatModeration.canModerate) return;

    const action = button.dataset.liveChatMod;
    const messageId = Number(button.dataset.messageId);
    const userId = Number(button.dataset.userId);
    const protectedTarget =
      userId === liveChatModeration.currentUserId ||
      liveChatModeration.protectedUserIds.has(userId);

    if (action !== "delete" && (!userId || protectedTarget)) return;
    if (action === "delete" && !messageId) return;

    const notice = $("#liveChatModerationNotice");
    button.disabled = true;

    try {
      if (action === "delete") {
        await liveApi(
          `/v1/live/${liveChatModeration.broadcastId}/moderation/messages/${messageId}`,
          { method: "DELETE" }
        );
      } else if (action === "timeout") {
        const minutes = Number(prompt("Timeout duration in minutes (1–1440):", "10"));
        if (!Number.isInteger(minutes) || minutes < 1 || minutes > 1440) return;

        await liveApi(
          `/v1/live/${liveChatModeration.broadcastId}/moderation/users/${userId}/timeout`,
          {
            method: "POST",
            body: JSON.stringify({ seconds: minutes * 60, reason: "" })
          }
        );
      } else if (action === "ban") {
        if (!confirm("Ban this viewer from this broadcast's chat?")) return;

        await liveApi(
          `/v1/live/${liveChatModeration.broadcastId}/moderation/users/${userId}/ban`,
          { method: "POST", body: JSON.stringify({ reason: "" }) }
        );
      }

      if (notice) notice.textContent = "Moderation action completed.";
      if (liveChatModeration.canModerate) refreshLiveChatModerationLists();
    } catch (error) {
      if (notice) notice.textContent = error.message || "Moderation action failed.";
    } finally {
      button.disabled = false;
    }
  });

  $("#liveChatModeratorsList")?.addEventListener("click", async event => {
    const button = event.target.closest("[data-live-mod-remove]");
    if (!button || !liveChatModeration.isOwner) return;

    const userId = Number(button.dataset.liveModRemove);
    if (!userId || !confirm("Remove this moderator?")) return;

    try {
      await liveApi(
        `/v1/live/${liveChatModeration.broadcastId}/moderators/${userId}`,
        { method: "DELETE" }
      );
      const notice = $("#liveChatModerationNotice");
      if (notice) notice.textContent = "Moderator removed.";
      refreshLiveChatModerationLists();
    } catch (error) {
      const notice = $("#liveChatModerationNotice");
      if (notice) notice.textContent = error.message || "Could not remove moderator.";
    }
  });

  $("#liveChatRestrictionsList")?.addEventListener("click", async event => {
    const button = event.target.closest("[data-live-chat-unrestrict]");
    if (!button || !liveChatModeration.canModerate) return;

    const userId = Number(button.dataset.liveChatUnrestrict);
    if (!userId || !confirm("Remove this viewer's chat restriction?")) return;

    try {
      await liveApi(
        `/v1/live/${liveChatModeration.broadcastId}/moderation/users/${userId}/restriction`,
        { method: "DELETE" }
      );
      const notice = $("#liveChatModerationNotice");
      if (notice) notice.textContent = "Chat restriction removed.";
      refreshLiveChatModerationLists();
    } catch (error) {
      const notice = $("#liveChatModerationNotice");
      if (notice) notice.textContent = error.message || "Could not remove restriction.";
    }
  });

  $("#liveChatForm")?.addEventListener("submit", event => {
    event.preventDefault();
    if (!authUser) {
      showAuthModal("login");
      return;
    }

    const input = $("#liveChatInput");
    const message = input?.value.trim() || "";
    if (!message) return;

    if (!liveRoomSocket || liveRoomSocket.readyState !== WebSocket.OPEN) {
      $("#liveChatNotice").textContent = "Chat is reconnecting. Please try again.";
      return;
    }

    liveRoomSocket.send(JSON.stringify({ type: "chat.send", message }));
    input.value = "";
    $("#liveChatNotice").textContent = "";
  });

  $("#liveChatSignIn")?.addEventListener("click", () => showAuthModal("login"));
  $("#liveHypeSignIn")?.addEventListener("click", () => showAuthModal("login"));

  $("#liveHypeToggle")?.addEventListener("click", () => {
    const controls = $("#liveHypeControls");
    const enabled = controls.hidden;
    controls.hidden = !enabled;
    $("#liveHypeToggle").setAttribute("aria-pressed", String(enabled));
    $("#liveHypeToggle").textContent =
      enabled ? "✨ Hide hype overlay" : "✨ Show hype overlay";
    $("#liveHypeStatus").textContent =
      enabled ? "Up to 20 reactions · 6-second cooldown" : "Reactions are off";
  });

  $$("[data-live-reaction]").forEach(button => {
    button.addEventListener("click", async () => {
      if (!authUser) {
        showAuthModal("login");
        return;
      }

      try {
        const result = await liveApi(
          `/v1/live/${encodeURIComponent(id)}/reactions`,
          {
            method: "POST",
            body: JSON.stringify({ reaction: button.dataset.liveReaction })
          }
        );

        const status = $("#liveHypeStatus");
        if (status) {
          status.textContent =
            `Hype burst: ${result.burst_count}/20 reactions!`;
        }
      } catch (error) {
        const status = $("#liveHypeStatus");
        if (status) status.textContent = error.message;
      }
    });
  });

  loadLiveRewards();

  if (signedIn) {
    liveApi("/v1/live/points").then(result => {
      updateLivePointsBalance(result.balance);
    }).catch(() => {
      const balance = $("#livePointsBalance");
      if (balance) balance.textContent = "Activity points unavailable";
    });
  }

  const refreshViewerCount = async () => {
    try {
      const broadcast = await liveApi(`/v1/live/${encodeURIComponent(id)}`);
      const count = $("#liveViewerCount");
      if (count) count.textContent = `${Number(broadcast.viewer_count) || 0} watching`;
    } catch (_) {
      const count = $("#liveViewerCount");
      if (count) count.textContent = "Viewer count unavailable";
    }
  };

  refreshViewerCount();
  liveRoomTimers.push(setInterval(refreshViewerCount, 15000));

  loadLiveBttvEmotes().then(() => {
    $("#liveChatMessages")?.querySelectorAll(".live-chat-message").forEach(row => {
      const body = row.querySelector("span");
      if (body?.dataset.rawMessage) {
        body.innerHTML = liveMessageHtml(body.dataset.rawMessage);
      }
    });
  });

  $("#closeLivePlayer").onclick = () => {
    stopLiveRoom();
    closeModal();
  };
}

function wireLive() {
  if(tab!=="Live") {
    if(liveDiscoveryTimer !== null) {
      clearInterval(liveDiscoveryTimer);
      liveDiscoveryTimer = null;
    }
    return;
  }

  if(liveDiscoveryTimer === null) {
    liveDiscoveryTimer = setInterval(() => {
      if(tab === "Live") loadLiveData(true);
    }, 30000);
  }
  $("#liveSignIn")?.addEventListener("click",()=>showAuthModal("login"));
  $("#refreshLive")?.addEventListener("click",()=>loadLiveData(true));
  $("#dismissLiveCredentials")?.addEventListener("click",()=>{liveOneTimeCredentials=null;render();});
  $("#copyLiveUrl")?.addEventListener("click",()=>copyLiveValue(liveOneTimeCredentials?.stream_url||""));
  $("#copyLiveKey")?.addEventListener("click",()=>copyLiveValue(liveOneTimeCredentials?.stream_key||""));

  $("#liveDiscoverySearch")?.addEventListener("input", event => {
    liveDiscoverQuery = event.currentTarget.value;
    if (liveDiscoverySearchTimer !== null) clearTimeout(liveDiscoverySearchTimer);
    liveDiscoverySearchTimer = setTimeout(() => {
      liveDiscoverySearchTimer = null;
      loadLiveDiscovery(true);
    }, 350);
  });

  $("#liveDiscoveryCategory")?.addEventListener("change", event => {
    liveDiscoverCategory = event.currentTarget.value;
    loadLiveDiscovery(true);
  });

  $("#liveDiscoverySort")?.addEventListener("change", event => {
    liveDiscoverSort = event.currentTarget.value;
    loadLiveDiscovery(true);
  });

  $$("[data-live-page]").forEach(button => {
    button.addEventListener("click", () => {
      const page = Number(button.dataset.livePage);
      if (!Number.isInteger(page) || page < 1 || page > liveDiscoverPages) return;
      liveDiscoverPage = page;
      loadLiveDiscovery();
    });
  });

  const scheduleInput = $("#liveCreateForm input[name=scheduled_at]");
  if (scheduleInput) {
    scheduleInput.min = localDateTimeInputValue(new Date(Date.now() + 60000));
  }

  $("#liveCreateForm")?.addEventListener("submit",async event=>{
    event.preventDefault();
    const form=event.currentTarget, button=$("#liveCreateSubmit"), message=$("#liveCreateMessage");
    const localSchedule = form.elements.scheduled_at.value;
    const parsedSchedule = localSchedule ? new Date(localSchedule) : null;

    if (parsedSchedule && !Number.isFinite(parsedSchedule.getTime())) {
      message.textContent="Choose a valid start date and time.";
      return;
    }
    if (parsedSchedule && parsedSchedule.getTime() <= Date.now() + 60000) {
      message.textContent="Choose a start time at least one minute in the future.";
      return;
    }

    const scheduledAt = parsedSchedule ? parsedSchedule.toISOString() : null;
    button.disabled=true;
    message.textContent=scheduledAt?"Scheduling broadcast…":"Creating broadcast…";
    try{
      const result=await liveApi("/v1/live",{method:"POST",body:JSON.stringify({
        title:form.elements.title.value.trim(),
        description:form.elements.description.value.trim(),
        category:form.elements.category.value,
        scheduled_at:scheduledAt
      })});
      liveOneTimeCredentials={
        broadcastId:Number(result.id),
        stream_key:result.stream_key,
        stream_url:result.stream_url,
        scheduled:result.status === "scheduled"
      };
      liveLoaded=false;
      await loadLiveData(true);
    }catch(error){
      message.textContent=error.message;
      button.disabled=false;
    }
  });

  $$("[data-live-reminder-signin]").forEach(button => {
    button.onclick = () => showAuthModal("login");
  });

  $$("[data-live-reminder]").forEach(button => {
    button.onclick = async () => {
      const broadcastId = Number(button.dataset.liveReminder);
      if (!Number.isSafeInteger(broadcastId) || broadcastId <= 0) return;

      const subscribed = liveReminderIds.has(broadcastId);
      button.disabled = true;
      try {
        await liveApi(`/v1/live/${broadcastId}/reminder`, {
          method: subscribed ? "DELETE" : "POST"
        });
        if (subscribed) liveReminderIds.delete(broadcastId);
        else liveReminderIds.add(broadcastId);
        render();
      } catch (error) {
        alert(error.message || "Could not update livestream reminder.");
        button.disabled = false;
      }
    };
  });

  $$("[data-live-watch]").forEach(b=>b.onclick=()=>watchLiveBroadcast(b.dataset.liveWatch,b.dataset.liveTitle));
  $$("[data-live-start]").forEach(b=>b.onclick=async()=>{
    if(!confirm("Start this scheduled broadcast? Its RTMP stream key will become active.")) return;
    b.disabled=true;
    try{
      await liveApi(`/v1/live/${b.dataset.liveStart}/start`,{method:"POST"});
      if(Number(liveOneTimeCredentials?.broadcastId) === Number(b.dataset.liveStart)) {
        liveOneTimeCredentials.scheduled=false;
      }
      liveLoaded=false;
      await loadLiveData(true);
    }catch(error){
      alert(error.message);
      b.disabled=false;
    }
  });

  $$("[data-live-reschedule]").forEach(button=>button.onclick=async()=>{
    const broadcastId=Number(button.dataset.liveReschedule);
    const currentDate=new Date(button.dataset.liveScheduledAt || "");
    const initialValue=Number.isFinite(currentDate.getTime())
      ? localDateTimeInputValue(currentDate)
      : "";
    const value=prompt(
      "Enter the new start time in your local timezone (YYYY-MM-DDTHH:mm):",
      initialValue
    );
    if(value===null) return;
    const nextDate=new Date(value);
    if(!Number.isFinite(nextDate.getTime()) || nextDate.getTime()<=Date.now()+60000){
      alert("Choose a valid start time at least one minute from now.");
      return;
    }
    button.disabled=true;
    try{
      await liveApi(`/v1/live/${broadcastId}/reschedule`,{
        method:"POST",
        body:JSON.stringify({scheduled_at:nextDate.toISOString()})
      });
      liveLoaded=false;
      await loadLiveData(true);
    }catch(error){
      alert(error.message || "Could not reschedule this broadcast.");
      button.disabled=false;
    }
  });

  $$("[data-live-cancel]").forEach(button=>button.onclick=async()=>{
    const broadcastId=Number(button.dataset.liveCancel);
    if(!confirm("Cancel this scheduled broadcast? Viewers who set a reminder will be notified.")) return;
    button.disabled=true;
    try{
      await liveApi(`/v1/live/${broadcastId}/cancel`,{method:"POST"});
      if(Number(liveOneTimeCredentials?.broadcastId)===broadcastId){
        liveOneTimeCredentials=null;
      }
      liveLoaded=false;
      await loadLiveData(true);
    }catch(error){
      alert(error.message || "Could not cancel this broadcast.");
      button.disabled=false;
    }
  });
  $$("[data-live-end]").forEach(b=>b.onclick=async()=>{
    if(!confirm("End this broadcast?")) return;
    b.disabled=true;
    try{await liveApi(`/v1/live/${b.dataset.liveEnd}/end`,{method:"POST"});liveLoaded=false;await loadLiveData(true);}
    catch(error){alert(error.message);b.disabled=false;}
  });
  $$("[data-live-rotate]").forEach(b=>b.onclick=async()=>{
    if(!confirm("Rotate this stream key? The old key will stop working.")) return;
    b.disabled=true;
    try{
      const result=await liveApi(`/v1/live/${b.dataset.liveRotate}/rotate-key`,{method:"POST"});
      liveOneTimeCredentials={
        broadcastId:Number(b.dataset.liveRotate),
        stream_key:result.stream_key,
        stream_url:result.stream_url,
        scheduled:b.dataset.liveScheduled === "true"
      };
      render();
    }catch(error){alert(error.message);b.disabled=false;}
  });
}

function render() {
  try {
    if (gamesActiveGameId &&
        (tab !== "Games" || !gamesSelectedId ||
         Number(gamesSelectedId) !== gamesActiveGameId)) {
      void stopGamePlaySession({refresh:false});
    }

    const primaryTab = primaryNavTab(tab);
    $$(".nav,.mobile-nav button").forEach(button=>
      button.classList.toggle("active",button.dataset.tab===primaryTab)
    );

    const views = {
      Home:home, Watch:watchHub, Explore:watchHub, Shorts:watchHub,
      Music:watchHub, Live:watchHub, Playlists:watchHub,
      Playlist:watchHub, Boards:boards, Communities:communities,
      DMs:dms, Games:games, Channel:creatorChannelPage
    };

    const view = $("#view");
    if (!view) return;

    view.innerHTML = (views[tab] || home)();
    $("#crumb").textContent =
      tab === "Home" ? "Home / " + feed :
      tab === "Playlist" ? "Watch / Playlists / " +
        (activePlaylistData?.playlist?.title || "Playlist") :
      WATCH_NAV_TABS.has(tab) ? "Watch / " +
        ({Watch:"Videos",Explore:"Search"}[tab] || tab) : tab;

    wire();
    wireWatchSections();
    wireWatchSearch();
    wirePlaylistUI();
    wireLive();

    if (tab === "Games") wireGames();
    if (tab === "Games") loadGamesData();
    if (tab === "Games" && authUser &&
        (gamesSection === "friends" || gamesSection === "invites")) loadGamesSocial();
    if (tab === "Games" && authUser && gamesSection === "achievements") loadGamesAchievements();
    if (tab === "Live") loadLiveData();
    if (tab === "Music") loadMusicData();
    if (tab === "Playlists") loadPlaylistLibrary();
    if (tab === "Shorts") loadShorts();
    if (tab === "Watch") loadDiscoveryVideos();
    if (tab === "Channel" && creatorChannelSection === "Videos") loadChannelVideos();
    if (tab === "Channel" && creatorChannelSection === "Games") loadChannelGames();
    if (tab === "Channel" && creatorChannelSection === "Gaming Activity") loadChannelGamesActivity();
    if (tab === "Channel" && creatorChannelSection === "My Cosmetics") {
      loadProfileCosmetics();
      loadProfileStyle();
    }
    if (tab === "Channel" && creatorChannelSection === "Analytics") loadCreatorAnalytics();
  } catch (error) {
    console.error("Katz-box page render failed:", error);
    const view = $("#view");
    if (view) {
      view.innerHTML = `<section class="panel-card">
        <h2>Could not display this page</h2>
        <p class="sub">${esc(error?.message || "Unexpected rendering error.")}</p>
        <button class="soft" id="retryCurrentView" type="button">Retry</button>
      </section>`;
      $("#retryCurrentView")?.addEventListener("click", () => render());
    }
  }
}
function modal(html){$("#modalContent").innerHTML=html;$("#modal").classList.add("show")}
function closeModal(){$("#modal").classList.remove("show")}

async function refreshMyAvatar(){
  if(!authUser?.username) return;
  try{
    const response=await fetch(
      API_BASE + "/v1/profiles/"+encodeURIComponent(authUser.username),
      {credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"}
    );
    if(!response.ok) return;
    const profile=await response.json();
    authUser.avatar_url=profile.avatar_url||null;
    authUser.display_name=profile.display_name||authUser.username;
    authUser.avatar_frame_style=profile.avatar_frame_style||null;
    authUser.avatar_decoration_style=profile.avatar_decoration_style||null;
    authUser.profile_badge_icons=profile.profile_badge_icons||"";
    authUser.nameplate_name=profile.nameplate_name||null;
    authUser.nameplate_style=profile.nameplate_style||null;
    for (const key of Object.keys(DEFAULT_PROFILE_STYLE)) {
      authUser[key] = profile[key] ?? DEFAULT_PROFILE_STYLE[key];
    }
  }catch(error){
    console.warn("Could not load profile avatar:",error);
  }
}

async function restoreAuthSession(){
  try{
    const response=await fetch(API_BASE + "/v1/auth/me",{
      method:"GET",
      credentials:"include",
      headers:{"Accept":"application/json"},
      cache:"no-store"
    });
    if(!response.ok) throw new Error("No active session");
    authUser=await response.json();
    await loadSocialState();
    await loadNotifications();
  }catch(_error){
    authUser=null;
  }
  await refreshMyAvatar();
  updateSidebarProfile();
  await loadFollowingFeed();
  if (tab === "Live") { liveLoaded = false; render(); }
}

function updateSidebarProfile(){
  const button = $(".left-bottom .profile");
  if(!button) return;

  const displayName = String(
    authUser?.display_name || authUser?.username || "Sign in"
  );
  const initial = displayName.trim().slice(0,1).toUpperCase() || "K";
  const avatar = authUser?.avatar_url
    ? `<img src="${esc(authUser.avatar_url)}" alt="" loading="lazy">`
    : esc(initial);
  const subtitle = authUser?.username
    ? "@" + authUser.username
    : "Sign in to your account";

  button.innerHTML = `<div class="avatar me">${avatar}</div>
    <div><b>${esc(displayName)}</b><small>${esc(subtitle)}</small></div>
    <span aria-hidden="true">⚙</span>`;
}


async function finishAuthSignIn(user){
  if(!user) throw new Error("Incomplete session response.");
  authUser=user;
  await loadSocialState();
  await refreshMyAvatar();
  updateSidebarProfile();
  closeModal();
  await loadFollowingFeed();
  if(tab==="Home") render();
}

function showTotpLogin(challenge){
  modal(`<button class="modal-close" id="totpLoginClose">×</button>
    <h2>Two-step verification</h2>
    <p class="sub">Enter the six-digit code from your authenticator app, or use one of your recovery codes.</p>
    <form id="totpLoginForm">
      <label class="sub" for="totpLoginCode">Authenticator or recovery code</label>
      <input class="search totp-code-input" id="totpLoginCode"
        type="text" inputmode="text" autocomplete="one-time-code"
        autocapitalize="characters" spellcheck="false"
        maxlength="64" required placeholder="123456 or recovery code"
        style="width:100%;margin:8px 0">
      <p id="totpLoginError" class="sub" role="alert"></p>
      <button class="primary" id="totpLoginSubmit" type="submit">Verify and sign in</button>
    </form>
    <button class="soft" id="totpLoginBack" type="button" style="margin-top:12px">Back to password sign in</button>`);

  $("#totpLoginClose").onclick=()=>showAuthModal("login");
  $("#totpLoginBack").onclick=()=>showAuthModal("login");

  $("#totpLoginForm").onsubmit=async event=>{
    event.preventDefault();
    const button=$("#totpLoginSubmit");
    const errorBox=$("#totpLoginError");
    button.disabled=true;
    button.textContent="Verifying…";
    errorBox.textContent="";

    try{
      const response=await fetch(API_BASE + "/v1/auth/totp/login",{
        method:"POST",
        credentials:"include",
        headers:{
          "Content-Type":"application/json",
          "X-Katzbox-Client":"web"
        },
        body:JSON.stringify({
          challenge,
          code:$("#totpLoginCode").value.trim()
        })
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Authenticator verification failed.");
      await finishAuthSignIn(data.user);
    }catch(error){
      errorBox.textContent=error.message;
      button.disabled=false;
      button.textContent="Verify and sign in";
      $("#totpLoginCode")?.focus();
    }
  };

  $("#totpLoginCode").focus();
}

function showAuthModal(mode="login", notice=""){
  const registering=mode==="register";
  modal(`<button class="modal-close" id="authClose">×</button>
    <h2>${registering?"Create your account":"Welcome back"}</h2>
    <p class="sub">Your account keeps your posts connected to you.</p>
    ${notice?`<p class="note" role="status">${esc(notice)}</p>`:""}
    <form id="authForm">
      ${registering?'<input class="search" id="authUsername" placeholder="Username" required minlength="3" maxlength="24" style="width:100%;margin:8px 0">':''}
      <input class="search" id="authEmail" type="email" autocomplete="email" placeholder="Email address" required style="width:100%;margin:8px 0">
      <input class="search" id="authPassword" type="password" autocomplete="${registering?'new-password':'current-password'}" placeholder="Password (at least 12 characters)" required minlength="12" maxlength="128" style="width:100%;margin:8px 0">
      <p id="authError" class="sub" role="alert"></p>
      <button class="primary" id="authSubmit" type="submit">${registering?"Create account":"Sign in"}</button>
    </form>
    ${!registering?`<div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:12px">
      <button class="soft" id="forgotPassword" type="button">Forgot password?</button>
      <button class="soft" id="resendVerification" type="button">Resend verification email</button>
    </div>`:""}
    <p class="sub" style="margin-top:14px">${registering?"Already registered?":"New to Katz-box?"}
      <button class="soft" id="authSwitch" type="button">${registering?"Sign in":"Create an account"}</button>
    </p>`);

  $("#authClose").onclick=closeModal;
  $("#authSwitch").onclick=()=>showAuthModal(registering?"login":"register");

  $("#forgotPassword")?.addEventListener("click",showForgotPassword);
  $("#resendVerification")?.addEventListener("click",async()=>{
    const email=$("#authEmail").value.trim();
    const errorBox=$("#authError");
    if(!email){
      errorBox.textContent="Enter your email address first.";
      $("#authEmail").focus();
      return;
    }
    try{
      const response=await fetch(API_BASE + "/v1/auth/resend-verification",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({email})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"HTTP "+response.status);
      errorBox.textContent=data.message||"If verification is needed, a link will be sent.";
    }catch(error){
      errorBox.textContent=error.message;
    }
  });

  $("#authForm").onsubmit=async event=>{
    event.preventDefault();
    const submit=$("#authSubmit");
    const errorBox=$("#authError");
    submit.disabled=true;
    submit.textContent=registering?"Creating…":"Signing in…";
    errorBox.textContent="";

    const payload={
      email:$("#authEmail").value.trim(),
      password:$("#authPassword").value
    };
    if(registering) payload.username=$("#authUsername").value.trim();

    try{
      const response=await fetch(
        `${API_BASE}/v1/auth/${registering?"register":"login"}`,
        {
          method:"POST",
          credentials:"include",
          headers:{"Content-Type":"application/json","X-Katzbox-Client":"web"},
          body:JSON.stringify(payload)
        }
      );
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"HTTP "+response.status);

      if(registering){
        showAuthModal("login",data.message||"Account created. Check the API terminal for your email verification link.");
        $("#authEmail").value=payload.email;
        return;
      }

      if(data.requires_totp === true){
        if(typeof data.challenge!=="string" || !data.challenge){
          throw new Error("The authenticator challenge was incomplete.");
        }
        showTotpLogin(data.challenge);
        return;
      }

      if(!data.user) throw new Error("Incomplete session response.");
      await finishAuthSignIn(data.user);
    }catch(error){
      errorBox.textContent=error.message;
      submit.disabled=false;
      submit.textContent=registering?"Create account":"Sign in";
    }
  };
}

function showForgotPassword(){
  modal(`<button class="modal-close" id="recoveryClose">×</button>
    <h2>Reset your password</h2>
    <p class="sub">Enter your account email. If it exists, a reset link will be issued.</p>
    <form id="forgotForm">
      <input class="search" id="recoveryEmail" type="email" autocomplete="email" placeholder="Email address" required style="width:100%;margin:8px 0">
      <p id="recoveryMessage" class="sub" role="status"></p>
      <button class="primary" id="recoverySubmit" type="submit">Send reset link</button>
    </form>
    <button class="soft" id="backToLogin" style="margin-top:12px">Back to sign in</button>`);
  $("#recoveryClose").onclick=closeModal;
  $("#backToLogin").onclick=()=>showAuthModal("login");
  $("#forgotForm").onsubmit=async event=>{
    event.preventDefault();
    const button=$("#recoverySubmit");
    const message=$("#recoveryMessage");
    button.disabled=true;
    button.textContent="Sending…";
    try{
      const response=await fetch(API_BASE + "/v1/auth/forgot-password",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({email:$("#recoveryEmail").value.trim()})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"HTTP "+response.status);
      message.textContent=data.message||"If an account exists, a reset link will be issued.";
    }catch(error){
      message.textContent=error.message;
    }finally{
      button.disabled=false;
      button.textContent="Send reset link";
    }
  };
}

function showResetPassword(token){
  modal(`<button class="modal-close" id="resetClose">×</button>
    <h2>Choose a new password</h2>
    <p class="sub">Use at least 12 characters. This will sign out existing sessions.</p>
    <form id="resetForm">
      <input class="search" id="newPassword" type="password" autocomplete="new-password" minlength="12" maxlength="128" placeholder="New password" required style="width:100%;margin:8px 0">
      <input class="search" id="confirmPassword" type="password" autocomplete="new-password" minlength="12" maxlength="128" placeholder="Confirm new password" required style="width:100%;margin:8px 0">
      <p id="resetMessage" class="sub" role="alert"></p>
      <button class="primary" id="resetSubmit" type="submit">Update password</button>
    </form>`);
  $("#resetClose").onclick=closeModal;
  $("#resetForm").onsubmit=async event=>{
    event.preventDefault();
    const password=$("#newPassword").value;
    const message=$("#resetMessage");
    if(password!==$("#confirmPassword").value){
      message.textContent="The passwords do not match.";
      return;
    }
    const button=$("#resetSubmit");
    button.disabled=true;
    button.textContent="Updating…";
    try{
      const response=await fetch(API_BASE + "/v1/auth/reset-password",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({token,password})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"HTTP "+response.status);
      authUser=null;
      updateSidebarProfile();
      showAuthModal("login",data.message||"Password updated. You can now sign in.");
    }catch(error){
      message.textContent=error.message;
      button.disabled=false;
      button.textContent="Update password";
    }
  };
}

async function handleAuthLink(){
  const params=new URLSearchParams(window.location.search);
  const verifyToken=params.get("verify");
  const resetToken=params.get("reset");
  if(!verifyToken&&!resetToken) return;

  // Remove the one-time token from browser history as soon as it is read.
  window.history.replaceState({},document.title,window.location.pathname);

  if(resetToken){
    showResetPassword(resetToken);
    return;
  }

  modal(`<h2>Verifying your email…</h2><p class="sub" id="verificationMessage">Please wait.</p>`);
  try{
    const response=await fetch(API_BASE + "/v1/auth/verify-email",{
      method:"POST",
      headers:{"Content-Type":"application/json"},
      body:JSON.stringify({token:verifyToken})
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"HTTP "+response.status);
    modal(`<h2>Email verified</h2><p class="sub">${esc(data.message||"You can now sign in.")}</p><button class="primary" id="verifiedSignIn">Sign in</button>`);
    $("#verifiedSignIn").onclick=()=>showAuthModal("login");
  }catch(error){
    modal(`<h2>Verification failed</h2><p class="sub" role="alert">${esc(error.message)}</p><button class="primary" id="verificationSignIn">Back to sign in</button>`);
    $("#verificationSignIn").onclick=()=>showAuthModal("login");
  }
}


async function openProfile(username){
  if(!username) return;
  modal('<p class="sub">Loading creator channel…</p>');
  try{
    const base=API_BASE + "";
    const [cr,pr]=await Promise.all([
      fetch(base+"/v1/channels/"+encodeURIComponent(username),{
        credentials:"include",cache:"no-store"
      }),
      fetch(base+"/v1/profiles/"+encodeURIComponent(username),{
        credentials:"include",cache:"no-store"
      })
    ]);
    const channel=await cr.json().catch(()=>({}));
    const profile=await pr.json().catch(()=>({}));
    if(!cr.ok) throw new Error(channel.error||"Channel unavailable.");
    if(!pr.ok) throw new Error(profile.error||"Profile unavailable.");

    creatorChannelData={...channel,profile};
    creatorChannelSection="Posts";
    tab="Channel";
    closeModal();
    $$(".nav,.mobile-nav button").forEach(
      b=>b.classList.toggle("active",b.dataset.tab===tab)
    );
    render();
  }catch(error){
    modal(`<button class="modal-close" id="profileClose">×</button>
      <h2>Channel unavailable</h2>
      <p class="sub">${esc(error.message)}</p>`);
    $("#profileClose").onclick=closeModal;
  }
}



function channelGamesKey(){
  return (creatorChannelData?.channel?.username || "").toLowerCase();
}

function channelGameCard(game){
  return gameCard(game).replace(/data-game-open=/g,"data-channel-game-open=");
}

function cosmeticSlotLabel(slot) {
  return ({
    avatar_frame: "Avatar frame",
    avatar_decoration: "Avatar decoration",
    profile_banner: "Profile banner",
    nameplate: "Nameplate",
    profile_badge: "Profile badge",
    profile_badge_1: "Badge slot 1",
    profile_badge_2: "Badge slot 2",
    profile_badge_3: "Badge slot 3"
  })[slot] || slot;
}


async function loadProfileStyle(force = false) {
  const key = authUser?.username?.toLowerCase() || "";
  if (!key) return;
  if (!force && profileStyleLoadedKey === key) return;
  if (profileStyleLoadingKey === key) return;

  profileStyleLoadingKey = key;
  profileStyleError = "";

  try {
    const result = await gamesApi("/v1/profile/style");
    if (authUser?.username?.toLowerCase() !== key) return;

    profileStyleData = { ...DEFAULT_PROFILE_STYLE, ...result };
    Object.assign(authUser, profileStyleData);
    profileStyleLoadedKey = key;
  } catch (error) {
    profileStyleError = error.message || "Could not load profile style.";
  } finally {
    if (authUser?.username?.toLowerCase() === key) {
      profileStyleLoadingKey = "";
      if (tab === "Channel" && creatorChannelSection === "My Cosmetics") {
        render();
      }
    }
  }
}

function profileStyleSelect(key, label, options, value) {
  return `<label class="profile-style-control">
    <span>${label}</span>
    <select class="search" data-profile-style-field="${key}">
      ${options.map(([option, name]) =>
        `<option value="${option}" ${option === value ? "selected" : ""}>${name}</option>`
      ).join("")}
    </select>
  </label>`;
}

function profileStyleColor(key, label, value, fallback) {
  const color = validProfileHex(value) ? value : fallback;
  return `<label class="profile-style-color">
    <span>${label}</span>
    <input type="color" value="${color}" data-profile-style-field="${key}">
  </label>`;
}

function renderProfileStyleCustomizer() {
  const style = { ...DEFAULT_PROFILE_STYLE, ...(profileStyleData || {}) };
  const fonts = [
    ["default", "Default"], ["sleek", "Sleek"],
    ["rounded", "Rounded"], ["pixel", "Pixel"],
    ["gothic", "Gothic"], ["handwritten", "Handwritten"],
    ["arcade", "Arcade"], ["terminal", "Terminal"],
    ["elegant", "Elegant"], ["comic", "Comic"],
    ["condensed", "Condensed"], ["display", "Display"]
  ];
  const effects = [
    ["solid", "Solid"], ["gradient", "Gradient"],
    ["neon", "Neon"], ["toon", "Toon"],
    ["pop", "Pop"], ["gummy", "Gummy"], ["prism", "Prism"]
  ];
  const themes = [
    ["dark", "Dark"], ["midnight", "Midnight"],
    ["aurora", "Aurora"], ["sakura", "Sakura"],
    ["ember", "Ember"], ["ocean", "Ocean"]
  ];
  const profileEffects = [
    ["none", "None"], ["aurora", "Aurora"],
    ["stardust", "Stardust"], ["electric_pulse", "Electric Pulse"],
    ["floating_stars", "Floating Stars"],
    ["falling_petals", "Falling Petals"],
    ["drifting_embers", "Drifting Embers"]
  ];

  const status = profileStyleLoadingKey
    ? "Loading your saved appearance…"
    : profileStyleError
      ? profileStyleError
      : "Changes preview instantly. Save to publish your appearance.";

  return `<section class="panel-card profile-style-customizer">
    <div class="games-social-head">
      <div>
        <h3>Profile Customizer</h3>
        <p class="sub">Create your own display-name style and profile look.</p>
      </div>
    </div>

    <div class="profile-style-preview">
      <small>LIVE PREVIEW</small>
      <span id="profileStylePreviewName"
        class="${profileNameClass(style)}"
        style="${profileNameStyle(style)}">Your display name</span>
    </div>

    <div class="profile-style-grid">
      ${profileStyleSelect("display_name_font", "Display-name font", fonts, style.display_name_font)}
      ${profileStyleSelect("display_name_effect", "Name effect", effects, style.display_name_effect)}
      ${profileStyleSelect("profile_theme", "Profile theme", themes, style.profile_theme)}
      ${profileStyleSelect("profile_effect", "Profile effect", profileEffects, style.profile_effect)}
    </div>

    <div class="profile-style-color-section">
      <h4>Name color</h4>
      ${profileStyleColor("name_color", "Solid / effect color", style.name_color, "#F0F1F4")}
    </div>

    <div class="profile-style-color-section" data-effect-group="gradient">
      <h4>Gradient colors</h4>
      <div class="profile-style-color-grid">
        ${profileStyleColor("gradient_start", "Start", style.gradient_start, "#65BAFF")}
        ${profileStyleColor("gradient_end", "End", style.gradient_end, "#B9F36B")}
      </div>
    </div>

    <div class="profile-style-color-section" data-effect-group="prism">
      <h4>Prism palette</h4>
      <div class="profile-style-color-grid">
        ${profileStyleColor("prism_color_1", "Color 1", style.prism_color_1, "#FF4FD8")}
        ${profileStyleColor("prism_color_2", "Color 2", style.prism_color_2, "#9B5CFF")}
        ${profileStyleColor("prism_color_3", "Color 3", style.prism_color_3, "#4DB7FF")}
        ${profileStyleColor("prism_color_4", "Color 4", style.prism_color_4, "#53E0C1")}
        ${profileStyleColor("prism_color_5", "Color 5", style.prism_color_5, "#FFE071")}
      </div>
    </div>

    <div class="profile-style-actions">
      <button class="primary" type="button" id="profileStyleSave">Save appearance</button>
      <button class="soft" type="button" id="profileStyleReset">Reset to defaults</button>
    </div>
    <p class="sub" id="profileStyleStatus" role="status">${esc(status)}</p>
  </section>`;
}

function getProfileStyleFromCustomizer() {
  const style = { ...DEFAULT_PROFILE_STYLE };
  $$("[data-profile-style-field]").forEach(input => {
    style[input.dataset.profileStyleField] = input.value;
  });
  return style;
}

function updateProfileStylePreview() {
  const style = getProfileStyleFromCustomizer();
  const preview = $("#profileStylePreviewName");

  if (preview) {
    preview.className = profileNameClass(style);
    preview.setAttribute("style", profileNameStyle(style));
  }

  $$("[data-effect-group]").forEach(group => {
    group.hidden = group.dataset.effectGroup !== style.display_name_effect;
  });
}

function renderProfileCosmetics() {
  const stylePanel = renderProfileStyleCustomizer();
  if (profileCosmeticsLoadingKey) {
    return `${stylePanel}<div class="empty">Loading your cosmetic collection…</div>`;
  }
  if (profileCosmeticsError) {
    return `${stylePanel}<div class="empty">${esc(profileCosmeticsError)}
      <button class="soft" id="cosmeticsRetry">Retry</button></div>`;
  }

  const items = profileCosmeticsData;
  const hasStarter = items.some(item => item.cosmetic_key === "gamer-starter-frame");
  const decorationKeys = [
    "neon-halo-decoration",
    "orbiting-rings-decoration",
    "celestial-crown-decoration",
    "pixel-sparks-decoration",
    "floral-wreath-decoration",
    "electric-aura-decoration"
  ];
  const ownedDecorationKeys = new Set(
    items.filter(item => item.slot === "avatar_decoration")
      .map(item => item.cosmetic_key)
  );
  const hasAllDecorations = decorationKeys.every(key => ownedDecorationKeys.has(key));
  const decorationClaim = hasAllDecorations ? "" : `
    <section class="panel-card cosmetic-starter-claim avatar-decoration-claim">
      <div class="cosmetic-starter-icon">💫</div>
      <div>
        <b>Avatar Decoration Collection</b>
        <p class="sub">Claim six permanent decorations: Neon Halo, Orbiting Rings, Celestial Crown, Pixel Sparks, Floral Wreath and Electric Aura.</p>
        <small class="sub">${ownedDecorationKeys.size} of 6 already collected</small>
      </div>
      <button class="primary" type="button" id="claimAvatarDecorations">Claim collection</button>
    </section>`;
  const starterClaim = hasStarter ? "" : `
    <section class="panel-card cosmetic-starter-claim">
      <div class="cosmetic-starter-icon">🎮</div>
      <div>
        <b>Gamer Starter Frame</b>
        <p class="sub">Free permanent neon-blue avatar frame. No achievements, levels or seasonal progress required.</p>
      </div>
      <button class="primary" type="button" id="claimGamerStarter">Claim free cosmetic</button>
    </section>`;
  if (!items.length) {
    return `${stylePanel}${starterClaim}${decorationClaim}<section class="panel-card cosmetics-empty">
      <div class="cosmetics-empty-icon">✨</div>
      <h3>Your collection starts here</h3>
      <p class="sub">Earn seasonal badges to unlock permanent avatar frames, profile banners, nameplates and profile badges. Once unlocked, they stay in your collection.</p>
      <button class="soft" type="button" data-channel-tab="Gaming Activity">View Gaming Activity</button>
    </section>`;
  }

  return `${stylePanel}${starterClaim}${decorationClaim}<section class="cosmetics-manager">
    <div class="games-social-head">
      <div>
        <h3>Your cosmetic collection</h3>
        <p class="sub">${items.length} permanently unlocked item${items.length===1?"":"s"}. Equipped items appear on your profile and posts.</p>
      </div>
    </div>
    <div class="cosmetic-inventory-grid">
      ${items.map(item => {
        const slots = item.slot === "profile_badge"
          ? ["profile_badge_1","profile_badge_2","profile_badge_3"]
          : [item.slot];
        const selected = item.equipped_slot || slots[0];
        const source = item.source_type === "season_badge"
          ? `Season reward · ${item.source_key.replaceAll("_"," ")}`
          : `${item.source_type.replaceAll("_"," ")} · ${item.source_key}`;

        return `<article class="cosmetic-inventory-card rarity-${esc(item.rarity)}">
          <div class="cosmetic-item-heading">
            <span class="cosmetic-item-icon">${esc(item.icon)}</span>
            <span class="cosmetic-rarity">${esc(item.rarity)}</span>
          </div>
          <h4>${esc(item.name)}</h4>
          <p>${esc(item.description)}</p>
          <small class="cosmetic-item-source">${esc(source)}</small>
          <small class="cosmetic-item-source">Unlocked ${esc(formatGamePlayedDate(item.unlocked_at))}</small>
          ${item.equipped_slot
            ? `<span class="cosmetic-equipped">✓ Equipped · ${esc(cosmeticSlotLabel(item.equipped_slot))}</span>`
            : '<span class="cosmetic-not-equipped">In your collection</span>'}
          <label class="sub">Equipment slot</label>
          <select class="search cosmetic-slot-select" data-cosmetic-slot>
            ${slots.map(slot => `<option value="${slot}" ${slot===selected?"selected":""}>${esc(cosmeticSlotLabel(slot))}</option>`).join("")}
          </select>
          <div class="cosmetic-item-actions">
            <button class="primary" type="button" data-cosmetic-equip="${esc(item.cosmetic_key)}">Equip</button>
            ${item.equipped_slot
              ? `<button class="soft" type="button" data-cosmetic-unequip="${esc(item.equipped_slot)}">Unequip</button>`
              : ""}
          </div>
        </article>`;
      }).join("")}
    </div>
  </section>`;
}

async function loadProfileCosmetics(force = false) {
  const key = authUser?.username?.toLowerCase() || "";
  if (!key) return;
  if (!force && profileCosmeticsLoadedKey === key) return;
  if (profileCosmeticsLoadingKey === key) return;

  const requestId = ++profileCosmeticsRequestId;
  profileCosmeticsLoadingKey = key;
  profileCosmeticsError = "";

  try {
    const result = await gamesApi("/v1/profile/cosmetics");
    if (requestId !== profileCosmeticsRequestId ||
        authUser?.username?.toLowerCase() !== key) return;

    profileCosmeticsData = Array.isArray(result) ? result : [];
    profileCosmeticsLoadedKey = key;
  } catch (error) {
    if (requestId === profileCosmeticsRequestId) {
      profileCosmeticsError = error.message || "Could not load cosmetics.";
      profileCosmeticsLoadedKey = key;
    }
  } finally {
    if (requestId === profileCosmeticsRequestId) {
      profileCosmeticsLoadingKey = "";
      if (tab === "Channel" && creatorChannelSection === "My Cosmetics") render();
    }
  }
}

async function refreshCosmeticViews() {
  const username = authUser?.username || "";
  if (!username) return;

  const activeSection = creatorChannelSection;
  const viewingOwnChannel = tab === "Channel" &&
    creatorChannelData?.channel?.username?.toLowerCase() === username.toLowerCase();

  await refreshMyAvatar();

  if (viewingOwnChannel) {
    await openProfile(username);
    creatorChannelSection = activeSection;
  }

  await loadProfileCosmetics(true);
  await loadApiPosts();
  if (authUser) await loadFollowingFeed();

  if (tab === "Home" || tab === "Channel") render();
}

async function loadChannelGames(force=false){
  const username = creatorChannelData?.channel?.username || "";
  const key = username.toLowerCase();
  if(!key) return;
  if(!force && channelGamesLoadedKey===key) return;
  if(channelGamesLoadingKey===key) return;

  const requestId = ++channelGamesRequestId;
  channelGamesLoadingKey = key;
  channelGamesError = "";

  try{
    const result = await gamesApi(
      "/v1/games/developer/" + encodeURIComponent(username)
    );

    if(requestId!==channelGamesRequestId) return;
    if(channelGamesKey()!==key) return;

    channelGamesData = Array.isArray(result) ? result : [];
    channelGamesLoadedKey = key;
  }catch(error){
    if(requestId===channelGamesRequestId){
      channelGamesError = error.message;
      channelGamesLoadedKey = key;
    }
  }finally{
    if(requestId===channelGamesRequestId){
      channelGamesLoadingKey = "";
      if(tab==="Channel" && creatorChannelSection==="Games") render();
    }
  }
}


async function loadChannelGamesActivity(force=false) {
  const username = creatorChannelData?.channel?.username || "";
  const key = username.toLowerCase();
  if (!key) return;
  if (!force && channelGamesActivityKey === key) return;
  if (channelGamesActivityLoadingKey === key) return;

  const profile = creatorChannelData?.profile || {};
  const own = !!authUser &&
    authUser.username.toLowerCase() === key;

  if (!own && !profile.games_activity_public) {
    channelGamesActivityData = [];
    channelGamesAchievementsData = [];
    channelGamesProgressionData = null;
    channelGamesSeasonBadgesData = [];
    channelGamesActivityError = "This creator keeps their gaming activity private.";
    channelGamesAchievementsError = "Gaming achievements are private.";
    channelGamesProgressionError = "Gaming progression is private.";
    channelGamesSeasonBadgesError = "Seasonal badges are private.";
    channelGamesActivityKey = key;
    render();
    return;
  }

  const requestId = ++channelGamesActivityRequestId;
  channelGamesActivityLoadingKey = key;
  channelGamesActivityError = "";
  channelGamesAchievementsError = "";
  channelGamesProgressionError = "";

  try {
    const [activityResult, achievementResult, progressionResult, seasonBadgesResult] = await Promise.allSettled([
      gamesApi("/v1/profiles/" + encodeURIComponent(username) + "/games-activity"),
      gamesApi("/v1/profiles/" + encodeURIComponent(username) + "/games-achievements"),
      gamesApi("/v1/profiles/" + encodeURIComponent(username) + "/games-progression"),
      gamesApi("/v1/profiles/" + encodeURIComponent(username) + "/games-season-badges")
    ]);

    if (requestId !== channelGamesActivityRequestId) return;
    if (channelGamesKey() !== key) return;

    if (activityResult.status === "fulfilled") {
      channelGamesActivityData = Array.isArray(activityResult.value)
        ? activityResult.value : [];
    } else {
      channelGamesActivityData = [];
      channelGamesActivityError = activityResult.reason?.message || "Could not load gaming activity.";
    }

    if (achievementResult.status === "fulfilled") {
      channelGamesAchievementsData = Array.isArray(achievementResult.value)
        ? achievementResult.value : [];
    } else {
      channelGamesAchievementsData = [];
      channelGamesAchievementsError = achievementResult.reason?.message || "Could not load earned achievements.";
    }

    if (progressionResult.status === "fulfilled") {
      channelGamesProgressionData = progressionResult.value;
    } else {
      channelGamesProgressionData = null;
      channelGamesProgressionError = progressionResult.reason?.message || "Could not load gamer level.";
    }

    if (seasonBadgesResult.status === "fulfilled") {
      channelGamesSeasonBadgesData = Array.isArray(seasonBadgesResult.value)
        ? seasonBadgesResult.value : [];
    } else {
      channelGamesSeasonBadgesData = [];
      channelGamesSeasonBadgesError = seasonBadgesResult.reason?.message || "Could not load seasonal badges.";
    }

    channelGamesActivityKey = key;
  } catch (error) {
    if (requestId === channelGamesActivityRequestId) {
      channelGamesActivityError = error.message;
      channelGamesActivityKey = key;
    }
  } finally {
    if (requestId === channelGamesActivityRequestId) {
      channelGamesActivityLoadingKey = "";
      if (tab === "Channel" && creatorChannelSection === "Gaming Activity") render();
    }
  }
}


function channelGamesActivityContent(own) {
  const profile = creatorChannelData?.profile || {};
  const key = channelGamesKey();

  if (!own && !profile.games_activity_public) {
    return '<div class="empty">This creator keeps their gaming activity private.</div>';
  }

  const privacyButton = own
    ? `<button class="soft" type="button" id="channelGamesActivityPrivacy">
        ${profile.games_activity_public ? "Make activity private" : "Make activity public"}
      </button>
      <p class="sub">Your gaming activity is currently ${profile.games_activity_public ? "public" : "private"}.</p>`
    : "";

  if (channelGamesActivityLoadingKey === key || channelGamesActivityKey !== key) {
    return `${privacyButton}<div class="empty">Loading gaming activity and badges…</div>`;
  }

  const totalSeconds = channelGamesActivityData.reduce(
    (sum, game) => sum + Number(game.total_play_seconds || 0), 0
  );

  const activityContent = channelGamesActivityError
    ? `<p class="note">${esc(channelGamesActivityError)}</p>`
    : channelGamesActivityData.length
      ? `<div class="games-activity-summary">
          <div><b>${channelGamesActivityData.length}</b><span>Recent games</span></div>
          <div><b>${formatGamePlaytime(totalSeconds)}</b><span>Combined playtime</span></div>
        </div>
        <div class="games-activity-list">
          ${channelGamesActivityData.map(game => `
            <article class="game-activity-row">
              <div class="game-friend-avatar">🎮</div>
              <div class="game-friend-info">
                <b>${esc(game.title)}</b>
                <small>${esc(game.genre)} · ${esc(game.game_type === "browser" ? "Browser" : "Native")}</small>
                <small>${formatGamePlaytime(game.total_play_seconds)} played · Last played ${esc(formatGamePlayedDate(game.last_played_at))}</small>
              </div>
              <button class="soft" type="button" data-channel-game-open="${Number(game.id)}">View game</button>
            </article>
          `).join("")}
        </div>`
      : '<p class="sub">No recorded game sessions yet.</p>';

  const progressionContent = channelGamesProgressionError
    ? `<p class="note">${esc(channelGamesProgressionError)}</p>`
    : channelGamesProgressionData
      ? renderGamerProgression(channelGamesProgressionData, true)
      : "";

  const badges = channelGamesAchievementsData;
  const seasonBadges = channelGamesSeasonBadgesData;
  const seasonGroups = [];

  for (const badge of seasonBadges) {
    let group = seasonGroups.find(item => item.season_key === badge.season_key);
    if (!group) {
      group = {season_key: badge.season_key, season_name: badge.season_name, badges: []};
      seasonGroups.push(group);
    }
    group.badges.push(badge);
  }

  const seasonBadgeContent = channelGamesSeasonBadgesError
    ? `<p class="note">${esc(channelGamesSeasonBadgesError)}</p>`
    : seasonGroups.length
      ? seasonGroups.map(group => `
          <section class="games-profile-season-group">
            <h4>${esc(group.season_name)}</h4>
            <div class="games-season-collection">
              ${group.badges.map(badge => `
                <article class="games-season-earned-card">
                  <span>${esc(badge.icon)}</span>
                  <div>
                    <b>${esc(badge.title)}</b>
                    <small>${Number(badge.reward_points) || 0} seasonal points</small>
                    <small>Unlocked ${esc(formatGamePlayedDate(badge.unlocked_at))}</small>
                  </div>
                </article>
              `).join("")}
            </div>
          </section>
        `).join("")
      : '<p class="sub">No seasonal badges earned yet.</p>';

  const badgeContent = channelGamesAchievementsError
    ? `<p class="note">${esc(channelGamesAchievementsError)}</p>`
    : badges.length
      ? `<div class="games-achievement-grid">
          ${badges.map(badge => `
            <article class="game-achievement-card unlocked">
              <div class="game-achievement-icon">${esc(badge.icon)}</div>
              <div class="game-achievement-info">
                <div class="game-achievement-title">
                  <b>${esc(badge.title)}</b>
                  <span class="game-achievement-earned">✓ Earned</span>
                </div>
                <p>${esc(badge.description)}</p>
                <small>${badge.game_title
                  ? `🎮 ${esc(badge.game_title)}`
                  : "🌟 Katz-box account achievement"}
                  · Unlocked ${esc(formatGamePlayedDate(badge.unlocked_at))}</small>
              </div>
            </article>
          `).join("")}
        </div>`
      : '<p class="sub">No achievements unlocked yet. Start playing to earn your first badges!</p>';

  const retryButton = own && (
    channelGamesActivityError ||
    channelGamesAchievementsError ||
    channelGamesProgressionError ||
    channelGamesSeasonBadgesError
  )
    ? '<button class="soft" type="button" id="channelGamesActivityRetry">Retry</button>'
    : "";

  return `${privacyButton}
    ${progressionContent ? `<section class="games-profile-level">
      <h3>Gamer level</h3>
      ${progressionContent}
    </section>` : ""}
    <section class="games-profile-activity">
      <h3>Gaming activity</h3>
      ${activityContent}
    </section>
    <section class="games-profile-badges">
      <div class="games-social-head">
        <div>
          <h3>Earned achievements</h3>
          <p class="sub">Account-wide and game-specific badges.</p>
        </div>
        <span class="game-social-count">${badges.length} earned</span>
      </div>
      ${badgeContent}
    </section>
    <section class="games-profile-badges games-profile-season-badges">
      <div class="games-social-head">
        <div>
          <h3>Seasonal badge collection</h3>
          <p class="sub">Limited-time badges earned across gaming seasons.</p>
        </div>
        <span class="game-social-count">${seasonBadges.length} earned</span>
      </div>
      ${seasonBadgeContent}
    </section>
    ${retryButton}`;
}

function channelVideoKey(){
  const username=creatorChannelData?.channel?.username||"";
  const own=!!authUser&&authUser.username.toLowerCase()===username.toLowerCase();
  return username.toLowerCase()+":"+(own?"owner":"public");
}

async function loadChannelVideos(force=false){
  const key=channelVideoKey();
  if(!key || channelVideosLoading) return;
  if(!force && channelVideosKey===key) return;

  channelVideosLoading=true;
  channelVideosError="";
  try{
    const own=key.endsWith(":owner");
    const path=own?"/v1/videos/mine":"/v1/videos/channel/"+encodeURIComponent(creatorChannelData.channel.username);
    const response=await fetch(API_BASE + ""+path,{
      credentials:"include",cache:"no-store",
      headers:{"Accept":"application/json"}
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not load videos.");
    channelVideosData=Array.isArray(data)?data:[];
    channelVideosKey=key;
  }catch(error){
    channelVideosError=error.message;
    channelVideosKey=key;
  }finally{
    channelVideosLoading=false;
    if(tab==="Channel"&&creatorChannelSection==="Videos") render();
  }
}

function channelVideoDuration(ms){
  if(!ms) return "Duration unavailable";
  const seconds=Math.floor(Number(ms)/1000);
  const h=Math.floor(seconds/3600);
  const m=Math.floor((seconds%3600)/60);
  const sec=seconds%60;
  return h
    ? `${h}:${String(m).padStart(2,"0")}:${String(sec).padStart(2,"0")}`
    : `${m}:${String(sec).padStart(2,"0")}`;
}


let activeSubtitleObjectUrls = [];

function disposePlayerSubtitles() {
  for (const url of activeSubtitleObjectUrls) {
    URL.revokeObjectURL(url);
  }
  activeSubtitleObjectUrls = [];
}

async function loadPlayerSubtitles(videoId, player, notice) {
  const select = $("#playerSubtitles");
  if (!select || !player) return;

  select.disabled = true;
  select.innerHTML = '<option value="">Loading subtitles…</option>';

  try {
    const base =
      API_BASE + "/v1/videos/" + Number(videoId) + "/subtitles";

    const response = await fetch(base, {
      credentials: "include",
      cache: "no-store"
    });
    const data = await response.json().catch(() => []);

    if (!response.ok) {
      throw new Error(data.error || "Could not load subtitles.");
    }

    const tracks = Array.isArray(data) ? data : [];

    if (!tracks.length) {
      select.innerHTML = '<option value="">Off · no subtitles available</option>';
      select.disabled = true;
      return;
    }

    const loaded = [];

    for (const track of tracks) {
      const fileResponse = await fetch(
        base + "/" + Number(track.id) + "/file",
        { credentials: "include", cache: "no-store" }
      );

      if (!fileResponse.ok) {
        console.warn("Subtitle unavailable:", track.label);
        continue;
      }

      const blob = await fileResponse.blob();
      const objectUrl = URL.createObjectURL(blob);
      activeSubtitleObjectUrls.push(objectUrl);

      const element = document.createElement("track");
      element.kind = "subtitles";
      element.label = String(track.label || track.language_code);
      element.srclang = String(track.language_code || "und");
      element.src = objectUrl;

      player.appendChild(element);
      loaded.push({
        id: String(track.id),
        metadata: track,
        element
      });
    }

    if (!loaded.length) {
      select.innerHTML = '<option value="">Off · subtitles unavailable</option>';
      select.disabled = true;
      return;
    }

    select.innerHTML =
      '<option value="">Off</option>' +
      loaded.map(item =>
        `<option value="${Number(item.id)}">${esc(item.metadata.label)} (${esc(item.metadata.language_code)})</option>`
      ).join("");

    const defaultTrack = loaded.find(item => item.metadata.is_default);
    select.value = defaultTrack?.id || "";

    const applySelection = () => {
      for (const item of loaded) {
        try {
          item.element.track.mode =
            item.id === select.value ? "showing" : "disabled";
        } catch (error) {
          console.warn("Could not change subtitle track:", error);
        }
      }
    };

    loaded.forEach(item => {
      item.element.addEventListener("load", applySelection);
    });

    select.disabled = false;
    select.onchange = applySelection;
    applySelection();

  } catch (error) {
    select.innerHTML = '<option value="">Subtitles unavailable</option>';
    select.disabled = true;
    if (notice) {
      notice.textContent = error.message || "Could not load subtitles.";
    }
  }
}

async function refreshVideoSubtitleManager(videoId) {
  const root = $("#videoSubtitleManagerList");
  if (!root) return;

  root.innerHTML = '<p class="sub">Loading subtitles…</p>';

  try {
    const response = await fetch(
      API_BASE + "/v1/videos/" + Number(videoId) + "/subtitles",
      { credentials: "include", cache: "no-store" }
    );
    const data = await response.json().catch(() => []);

    if (!response.ok) {
      throw new Error(data.error || "Could not load subtitle tracks.");
    }

    const tracks = Array.isArray(data) ? data : [];

    if (!tracks.length) {
      root.innerHTML = '<div class="empty">No subtitles uploaded yet.</div>';
      return;
    }

    root.innerHTML = tracks.map(track => `
      <article class="video-subtitle-manager-row">
        <div>
          <strong>${esc(track.label)}</strong>
          <small>${esc(track.language_code)} · ${track.is_default ? "Default subtitle" : "Additional subtitle"}</small>
        </div>
        <div class="video-subtitle-manager-actions">
          <button class="soft" type="button"
            data-subtitle-default="${Number(track.id)}"
            ${track.is_default ? "disabled" : ""}>Make default</button>
          <button class="soft" type="button"
            data-subtitle-delete="${Number(track.id)}">Delete</button>
        </div>
      </article>
    `).join("");

    root.querySelectorAll("[data-subtitle-default]").forEach(button => {
      button.addEventListener("click", async () => {
        const id = Number(button.dataset.subtitleDefault);
        button.disabled = true;

        try {
          const result = await fetch(
            API_BASE + "/v1/videos/" +
              Number(videoId) + "/subtitles/" + id + "/default",
            { method: "PUT", credentials: "include" }
          );
          const body = await result.json().catch(() => ({}));
          if (!result.ok) {
            throw new Error(body.error || "Could not set default subtitle.");
          }
          await refreshVideoSubtitleManager(videoId);
        } catch (error) {
          alert(error.message);
          button.disabled = false;
        }
      });
    });

    root.querySelectorAll("[data-subtitle-delete]").forEach(button => {
      button.addEventListener("click", async () => {
        const id = Number(button.dataset.subtitleDelete);
        if (!confirm("Delete this subtitle track?")) return;

        button.disabled = true;

        try {
          const result = await fetch(
            API_BASE + "/v1/videos/" +
              Number(videoId) + "/subtitles/" + id,
            { method: "DELETE", credentials: "include" }
          );
          const body = await result.json().catch(() => ({}));
          if (!result.ok) {
            throw new Error(body.error || "Could not delete subtitle.");
          }
          await refreshVideoSubtitleManager(videoId);
        } catch (error) {
          alert(error.message);
          button.disabled = false;
        }
      });
    });

  } catch (error) {
    root.innerHTML = `<div class="empty">${esc(error.message)}</div>`;
  }
}

function openVideoSubtitleManager(videoId, title) {
  const id = Number(videoId);

  modal(`
    <button class="modal-close" id="videoSubtitleManagerClose">×</button>
    <h2>Manage subtitles</h2>
    <p class="sub">${esc(title || "Video")} · WebVTT and SubRip subtitle tracks (SRT is converted for playback)</p>

    <form id="videoSubtitleUploadForm" class="music-form" enctype="multipart/form-data">
      <label>Language code
        <input class="search" name="language_code" maxlength="35"
          required placeholder="en, de, en-US">
      </label>
      <label>Display name
        <input class="search" name="label" maxlength="100"
          required placeholder="English, Deutsch">
      </label>
      <label class="video-subtitle-default">
        <input type="checkbox" name="is_default" value="true">
        Set as default subtitles
      </label>
      <label>Subtitle file (.vtt or .srt)
        <input class="search" type="file" name="file"
          accept=".vtt,.srt,text/vtt,application/x-subrip,text/plain" required>
      </label>
      <p class="sub">Maximum 2 MB. SRT files are converted to WebVTT automatically.</p>
      <button class="primary" type="submit" id="videoSubtitleUploadButton">
        Upload subtitles
      </button>
      <p class="sub" id="videoSubtitleUploadMessage" role="status"></p>
    </form>

    <h3>Uploaded subtitle tracks</h3>
    <div id="videoSubtitleManagerList">
      <p class="sub">Loading subtitles…</p>
    </div>
  `);

  $("#videoSubtitleManagerClose").onclick = closeModal;

  $("#videoSubtitleUploadForm").addEventListener("submit", async event => {
    event.preventDefault();

    const form = event.currentTarget;
    const button = $("#videoSubtitleUploadButton");
    const message = $("#videoSubtitleUploadMessage");
    const payload = new FormData(form);

    payload.set(
      "is_default",
      form.querySelector('[name="is_default"]').checked ? "true" : "false"
    );

    button.disabled = true;
    message.textContent = "Uploading subtitle file…";

    try {
      const response = await fetch(
        API_BASE + "/v1/videos/" + id + "/subtitles",
        {
          method: "POST",
          credentials: "include",
          body: payload
        }
      );

      const data = await response.json().catch(() => ({}));
      if (!response.ok) {
        throw new Error(data.error || "Could not upload subtitles.");
      }

      form.reset();
      message.textContent = "Subtitle track uploaded successfully.";
      await refreshVideoSubtitleManager(id);

    } catch (error) {
      message.textContent = error.message;
    } finally {
      button.disabled = false;
    }
  });

  refreshVideoSubtitleManager(id);
}

function channelVideosContent(own){
  if(channelVideosLoading) return '<div class="empty">Loading videos…</div>';
  if(channelVideosError) return `<div class="empty">${esc(channelVideosError)}<br><button class="soft" id="channelVideosRefresh">Try again</button></div>`;

  const categories=[
    ["all","All"],
    ["normal","Normal videos"],
    ["shorts","Shorts"],
    ["streams","Streams"]
  ];
  const categoryTabs=categories.map(([key,label])=>
    `<button class="tab ${channelLibraryCategory===key?"active":""}" data-channel-library-category="${key}">${label}</button>`
  ).join("");

  const matchesCategory=v=>
    channelLibraryCategory==="all" ||
    (channelLibraryCategory==="normal" && !v.is_short && !Number(v.live_broadcast_id)) ||
    (channelLibraryCategory==="shorts" && v.is_short) ||
    (channelLibraryCategory==="streams" && Number(v.live_broadcast_id)>0);

  const sortVideos=items=>items.slice().sort((a,b)=>{
    if(channelLibrarySort==="title-asc") return String(a.title||"").localeCompare(String(b.title||""));
    if(channelLibrarySort==="title-desc") return String(b.title||"").localeCompare(String(a.title||""));
    const dateA=Date.parse(a.created_at||"")||0;
    const dateB=Date.parse(b.created_at||"")||0;
    return channelLibrarySort==="oldest"?dateA-dateB:dateB-dateA;
  });

  const ready=sortVideos(channelVideosData.filter(v=>v.status==="ready"&&matchesCategory(v)));
  const pending=own?sortVideos(channelVideosData.filter(v=>
    (v.status==="processing"||v.status==="failed")&&matchesCategory(v)
  )):[];

  let emptyMessage="No videos in this category yet.";
  if(channelLibraryCategory==="streams"){
    emptyMessage=own?"Completed livestream recordings will appear here after processing. Choose Public or Unlisted to publish a replay.":"No public livestream replays published yet.";
  }else if(channelLibraryCategory==="shorts"){
    emptyMessage="No Shorts here yet. Upload a portrait video and choose Short as its type.";
  }else if(channelLibraryCategory==="normal"){
    emptyMessage="No normal videos here yet. Upload a video and choose Normal Video as its type.";
  }else if(!own){
    emptyMessage="No public videos published yet.";
  }

  const renderReadyCard=(v,showVisibility=true)=>`
    <article class="channel-video-card">
      <button class="channel-video-thumb" data-video-play="${Number(v.id)}" aria-label="Play ${esc(v.title)}">
        <img src="${API_BASE}/v1/videos/${Number(v.id)}/poster" alt="" loading="lazy">
        <span class="channel-video-play">▶</span>
      </button>
      <div class="channel-video-info">
        <b>${esc(v.title)}</b>
        <p class="sub">${Number(v.live_broadcast_id)>0?"Livestream replay · ":""}${channelVideoDuration(v.duration_ms)} · ${esc(v.visibility)}</p>
        ${own&&showVisibility&&!v.scheduled_publish_at?`<label class="video-visibility-control">Visibility
          <select class="search" data-video-visibility="${Number(v.id)}">
            <option value="private" ${v.visibility==="private"?"selected":""}>Private</option>
            <option value="unlisted" ${v.visibility==="unlisted"?"selected":""}>Unlisted</option>
            <option value="public" ${v.visibility==="public"?"selected":""}>Public</option>
          </select>
        </label>`:""}
        ${own&&showVisibility&&v.scheduled_publish_at?`
          <p class="video-scheduled-note">Scheduled for ${esc(formatLiveSchedule(v.scheduled_publish_at))} · ${esc(v.scheduled_visibility||"public")} · your local time.</p>
          <button class="soft" type="button" data-video-cancel-schedule="${Number(v.id)}">Cancel schedule</button>`:""}
        ${own&&showVisibility&&!Number(v.live_broadcast_id)&&!v.scheduled_publish_at?`
          <form class="video-schedule-form" data-video-schedule="${Number(v.id)}">
            <label>Schedule publication
              <input class="search" type="datetime-local" name="scheduled_at"
                min="${localDateTimeInputValue(new Date(Date.now()+2*60*1000))}"
                max="${localDateTimeInputValue(new Date(Date.now()+365*24*60*60*1000))}"
                value="${localDateTimeInputValue(new Date(Date.now()+60*60*1000))}" required>
            </label>
            <label>Publish as
              <select class="search" name="visibility">
                <option value="public" selected>Public</option>
                <option value="unlisted">Unlisted</option>
              </select>
            </label>
            <button class="soft" type="submit">Schedule video</button>
          </form>`:""}
        ${v.description?`<p>${esc(v.description)}</p>`:""}
        ${v.visibility==="public"?`<button class="soft" type="button" data-add-playlist-content data-content-type="video" data-content-id="${Number(v.id)}">＋ Add to playlist</button>`:""}
        ${own?`<button class="soft" type="button" data-video-subtitles="${Number(v.id)}">Subtitles</button>`:""}
        ${own?`<button class="soft channel-video-remove" data-video-remove="${Number(v.id)}">Remove video</button>`:""}
      </div>
    </article>
  `;

  const cards=ready.map(v=>renderReadyCard(v)).join("");

  const renderPendingCard=(v,showVisibility=true)=>`
    <div class="channel-video-pending">
      <div><b>${esc(v.title)}</b><p class="sub">${v.status==="failed"?"Processing failed":Number(v.live_broadcast_id)>0?"Processing replay":"Processing video"} · ${esc(v.visibility)}</p>
        ${own&&showVisibility&&!v.scheduled_publish_at?`<label class="video-visibility-control">Visibility
          <select class="search" data-video-visibility="${Number(v.id)}">
            <option value="private" ${v.visibility==="private"?"selected":""}>Private</option>
            <option value="unlisted" ${v.visibility==="unlisted"?"selected":""}>Unlisted</option>
            <option value="public" ${v.visibility==="public"?"selected":""}>Public</option>
          </select>
        </label>`:""}
        ${own&&showVisibility&&v.scheduled_publish_at?`
          <p class="video-scheduled-note">Scheduled for ${esc(formatLiveSchedule(v.scheduled_publish_at))} · ${esc(v.scheduled_visibility||"public")} · your local time.</p>
          <button class="soft" type="button" data-video-cancel-schedule="${Number(v.id)}">Cancel schedule</button>`:""}
        ${own&&showVisibility&&!Number(v.live_broadcast_id)&&v.status==="processing"&&!v.scheduled_publish_at?`
          <form class="video-schedule-form" data-video-schedule="${Number(v.id)}">
            <label>Schedule publication
              <input class="search" type="datetime-local" name="scheduled_at"
                min="${localDateTimeInputValue(new Date(Date.now()+2*60*1000))}"
                max="${localDateTimeInputValue(new Date(Date.now()+365*24*60*60*1000))}"
                value="${localDateTimeInputValue(new Date(Date.now()+60*60*1000))}" required>
            </label>
            <label>Publish as
              <select class="search" name="visibility">
                <option value="public" selected>Public</option>
                <option value="unlisted">Unlisted</option>
              </select>
            </label>
            <button class="soft" type="submit">Schedule video</button>
          </form>`:""}
        ${Number(v.live_broadcast_id)>0 && v.status==="failed"
          ? `<p class="sub replay-processing-error">${esc(v.processing_error || "Replay processing failed.")}</p>
             <p class="sub">${Math.min(5,Math.max(0,Number(v.processing_attempts)||0))} of 5 automatic attempts used.</p>`
          : ""}
      </div>
      ${v.status==="failed" && Number(v.live_broadcast_id)>0 && own
        ? `<button class="soft" data-replay-retry="${Number(v.id)}">Retry processing</button>`
        : v.status==="failed"
          ? `<span class="sub">Upload again to retry</span>`
          : '<span class="sub">Queued</span>'}
      <button class="soft" data-video-remove="${Number(v.id)}">Remove</button>
    </div>
  `;

  const pendingHtml=pending.map(v=>renderPendingCard(v)).join("");

  const groupedStreamsHtml=(()=>{
    if(channelLibraryCategory!=="streams") return "";

    const groups=new Map();
    [...ready,...pending].forEach(v=>{
      const broadcastId=Number(v.live_broadcast_id);
      if(!Number.isSafeInteger(broadcastId)||broadcastId<=0) return;
      if(!groups.has(broadcastId)) groups.set(broadcastId,[]);
      groups.get(broadcastId).push(v);
    });

    return [...groups.entries()].map(([broadcastId,items])=>{
      const ordered=sortVideos(items);
      const readyItems=ordered.filter(v=>v.status==="ready");
      const pendingItems=ordered.filter(v=>v.status==="processing"||v.status==="failed");
      const visibilityValues=new Set(ordered.map(v=>v.visibility));
      const groupVisibility=visibilityValues.size===1?[...visibilityValues][0]:"mixed";
      const titleSource=ordered.find(v=>String(v.title||"").trim())?.title||"";
      const groupTitle=String(titleSource).replace(/^Replay\s*·\s*/,"")||
        "Livestream replay #"+broadcastId;
      const totalDuration=ordered.reduce(
        (sum,v)=>sum+Math.max(0,Number(v.duration_ms)||0),0
      );
      const durationLabel=totalDuration>0
        ? channelVideoDuration(totalDuration)
        : "Duration processing";
      const statusLabel=
        readyItems.length+" ready"+
        (pendingItems.length?" · "+pendingItems.length+" processing":"");

      const chronologicalReady=readyItems.slice().sort((a,b)=>{
        const dateA=Date.parse(a.created_at||"")||0;
        const dateB=Date.parse(b.created_at||"")||0;
        return dateA-dateB||Number(a.id)-Number(b.id);
      });
      const savedProgress=readLiveReplayProgress(broadcastId);
      const resumeIndex=savedProgress
        ? chronologicalReady.findIndex(v=>Number(v.id)===savedProgress.video_id)
        : -1;
      const canResume=resumeIndex>=0;
      const resumeDescription=canResume
        ? "Saved at segment "+(resumeIndex+1)+" · "+
          formatLiveReplayTime(savedProgress.current_time)
        : "";

      return `
        <section class="panel-card channel-stream-group">
          <div class="channel-stream-group-header">
            <div>
              <h3>${esc(groupTitle)}</h3>
              <p class="sub">${ordered.length} recording ${ordered.length===1?"segment":"segments"} · ${durationLabel} · ${statusLabel}</p>
              ${canResume?`<p class="sub">${resumeDescription}</p>`:""}
              ${readyItems.length?`<button class="primary" type="button" data-replay-play="${broadcastId}">${canResume?"▶ Resume replay":pendingItems.length?"▶ Play available segments":"▶ Play full replay"}</button>`:""}
              ${canResume?`<button class="soft" type="button" data-replay-start-over="${broadcastId}">Start from beginning</button>`:""}
              ${own?`<button class="soft" type="button" data-replay-details="${broadcastId}">Edit livestream details</button>`:""}
            </div>
            ${own?`<label class="video-visibility-control">All replay segments
              <select class="search" data-replay-visibility="${broadcastId}"
                aria-label="Set visibility for all segments of this livestream">
                <option value="mixed" disabled ${groupVisibility==="mixed"?"selected":""}>Mixed — choose to apply to all</option>
                <option value="private" ${groupVisibility==="private"?"selected":""}>Private</option>
                <option value="unlisted" ${groupVisibility==="unlisted"?"selected":""}>Unlisted</option>
                <option value="public" ${groupVisibility==="public"?"selected":""}>Public</option>
              </select>
            </label>`:""}
          </div>
          ${pendingItems.map(v=>renderPendingCard(v,false)).join("")}
          ${readyItems.length?`<div class="channel-video-grid">${readyItems.map(v=>renderReadyCard(v,false)).join("")}</div>`:""}
        </section>
      `;
    }).join("");
  })();

  return `${own?`
    <section class="panel-card channel-video-upload">
      <h3>Upload a video</h3>
      <p class="sub">MP4, WebM, MOV or MKV · Maximum 512 MB · Up to 2 hours</p>
      <form id="channelVideoUpload" class="music-form" enctype="multipart/form-data">
        <label>Video title
          <input class="search" name="title" maxlength="160" required placeholder="Give your video a title">
        </label>
        <label>Description
          <textarea class="search" name="description" maxlength="3000" rows="3" placeholder="Tell viewers about this video"></textarea>
        </label>
        <label>Visibility
          <select class="search" name="visibility">
            <option value="private">Private — only you</option>
            <option value="unlisted">Unlisted — anyone with the link</option>
            <option value="public">Public — show on your channel</option>
          </select>
        </label>
        <label>Video file
          <input class="search" type="file" name="file" accept="video/mp4,video/webm,video/quicktime,video/x-matroska,.mp4,.webm,.mov,.mkv" required>
        </label>
        <label>Video type
          <select class="search" name="video_type" required>
            <option value="normal">Normal Video</option>
            <option value="short">Short — portrait, up to 3 minutes</option>
          </select>
        </label>

        <section class="video-upload-subtitles">
          <h4>Subtitles (optional)</h4>
          <p class="sub">Attach a WebVTT (.vtt) or SubRip (.srt) subtitle file during upload. Maximum 2 MB.</p>
          <label>Subtitle language
            <input class="search" name="subtitle_language_code"
              maxlength="35" placeholder="en, de, en-US">
          </label>
          <label>Subtitle display name
            <input class="search" name="subtitle_label"
              maxlength="100" placeholder="English, Deutsch">
          </label>
          <label>Subtitle file
            <input class="search" type="file" name="subtitle_file"
              accept=".vtt,.srt,text/vtt,application/x-subrip,text/plain">
          </label>
          <label class="video-subtitle-default">
            <input type="checkbox" name="subtitle_is_default" value="true">
            Use as default subtitles
          </label>
        </section>

        <button class="primary" type="submit" id="channelVideoSubmit">Upload video</button>
        <p class="sub" id="channelVideoMessage" role="status"></p>
      </form>
    </section>
    <div class="channel-video-toolbar"><h3>Your videos</h3><button class="soft" id="channelVideosRefresh">Refresh</button></div>
  `:`<div class="channel-video-toolbar"><h3>Videos</h3><button class="soft" id="channelVideosRefresh">Refresh</button></div>`}
  <div class="channel-library-controls">
    <div class="channel-library-categories">${categoryTabs}</div>
    <label class="channel-library-sort">Sort by
      <select class="search" id="channelLibrarySort">
        <option value="newest" ${channelLibrarySort==="newest"?"selected":""}>Newest first</option>
        <option value="oldest" ${channelLibrarySort==="oldest"?"selected":""}>Oldest first</option>
        <option value="title-asc" ${channelLibrarySort==="title-asc"?"selected":""}>Title A–Z</option>
        <option value="title-desc" ${channelLibrarySort==="title-desc"?"selected":""}>Title Z–A</option>
      </select>
    </label>
  </div>
  ${channelLibraryCategory==="streams"
    ? (groupedStreamsHtml||`<div class="empty">${emptyMessage}</div>`)
    : `${pendingHtml}${cards?`<div class="channel-video-grid">${cards}</div>`:(!pendingHtml?`<div class="empty">${emptyMessage}</div>`:"")}`}`;
}


async function loadVideoSocial(id){
  const root=$("#videoSocial");
  if(!root) return;

  root.innerHTML='<p class="sub">Loading comments and reactions…</p>';

  try{
    const base=API_BASE + "/v1/videos/"+Number(id);
    const [reactionResponse,commentResponse]=await Promise.all([
      fetch(base+"/reactions",{credentials:"include"}),
      fetch(base+"/comments",{credentials:"include"})
    ]);

    const reactions=await reactionResponse.json().catch(()=>({}));
    const comments=await commentResponse.json().catch(()=>[]);
    if(!reactionResponse.ok) throw new Error(reactions.error||"Could not load reactions.");
    if(!commentResponse.ok) throw new Error(comments.error||"Could not load comments.");

    const video=channelVideosData.find(v=>Number(v.id)===Number(id)) ||
      (activeSocialVideo && Number(activeSocialVideo.id)===Number(id)?activeSocialVideo:null);
    const ownId=Number(authUser?.id||0);
    const ownerId=Number(video?.user_id||0);
    const canModerate=ownId>0&&ownId===ownerId;


    const commentById=new Map(comments.map(c=>[Number(c.id),c]));
    const childrenByParent=new Map();

    comments.forEach(c=>{
      const parent=Number(c.parent_id||0);
      if(!childrenByParent.has(parent)) childrenByParent.set(parent,[]);
      childrenByParent.get(parent).push(c);
    });

    const renderComment=(c,depth=0)=>{
      const id=Number(c.id);
      const parent=commentById.get(Number(c.parent_id||0));
      const canDelete=ownId>0&&(
        Number(c.author_id)===ownId||canModerate
      );
      const deleted=Boolean(c.is_deleted);

      const replies=(childrenByParent.get(id)||[])
        .map(reply=>renderComment(reply,depth+1)).join("");

      return `
        <article class="video-comment ${depth?"video-comment-reply":""}"
          data-comment="${id}" style="--reply-depth:${Math.min(depth,5)}">
          <div class="video-comment-body">
            ${parent?`<div class="video-reply-context">↳ Replying to <strong>@User ${Number(parent.author_id)}</strong></div>`:""}
            <strong>@User ${Number(c.author_id)}</strong>
            <p>${deleted?"Comment deleted":esc(c.body)}</p>
            <div class="video-comment-actions">
              ${!deleted?`<button class="soft" data-video-reply="${id}">Reply to @User ${Number(c.author_id)}</button>`:""}
              ${canDelete&&!deleted?`<button class="soft" data-video-comment-delete="${id}">Delete</button>`:""}
            </div>
          </div>
          ${replies?`<div class="video-comment-replies">${replies}</div>`:""}
        </article>`;
    };

    const commentHtml=(childrenByParent.get(0)||[])
      .map(c=>renderComment(c)).join("");


    root.innerHTML=`
      <div class="video-reactions">
        <button class="soft ${reactions.my_reaction==="like"?"active":""}" id="videoLike">
          👍 <span>${Number(reactions.likes||0)}</span>
        </button>
        <button class="soft ${reactions.my_reaction==="dislike"?"active":""}" id="videoDislike">
          👎 <span>${Number(reactions.dislikes||0)}</span>
        </button>
      </div>
      <section class="video-comments">
        <h3>Comments (${comments.filter(c=>!c.is_deleted).length})</h3>
        <form id="videoCommentForm">
          <input type="hidden" name="parent_id" id="videoCommentParent">
          <textarea class="search" name="body" maxlength="5000" rows="3"
            placeholder="${authUser?"Write a comment…":"Sign in to comment"}"
            ${authUser?"":"disabled"} required></textarea>
          <div class="video-comment-compose">
            <span class="sub" id="videoReplyLabel"></span>
            <button class="soft" type="button" id="videoReplyCancel" hidden>Cancel reply</button>
            <button class="primary" type="submit" ${authUser?"":"disabled"}>Comment</button>
          </div>
        </form>
        <div class="video-comment-list">
          ${commentHtml||'<p class="sub">No comments yet. Start the conversation.</p>'}
        </div>
      </section>`;

    const setReaction=async reaction=>{
      if(!authUser){showAuthModal("login");return;}
      const current=reactions.my_reaction;
      const response=await fetch(base+"/reaction",{
        method:current===reaction?"DELETE":"POST",
        credentials:"include",
        headers:{"Content-Type":"application/json"},
        body:current===reaction?undefined:JSON.stringify({reaction})
      });
      const result=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(result.error||"Could not update reaction.");
      await loadVideoSocial(id);
    };

    $("#videoLike").onclick=()=>setReaction("like").catch(e=>alert(e.message));
    $("#videoDislike").onclick=()=>setReaction("dislike").catch(e=>alert(e.message));

    $("#videoCommentForm")?.addEventListener("submit",async event=>{
      event.preventDefault();
      if(!authUser){showAuthModal("login");return;}
      const form=event.currentTarget;
      const button=form.querySelector('button[type="submit"]');
      const body=form.elements.body.value.trim();
      if(!body) return;
      button.disabled=true;
      try{
        const parentValue=$("#videoCommentParent").value;
        const response=await fetch(base+"/comments",{
          method:"POST",
          credentials:"include",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({
            body,
            parent_id:parentValue?Number(parentValue):null
          })
        });
        const result=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(result.error||"Could not post comment.");
        await loadVideoSocial(id);
      }catch(error){
        alert(error.message);
        button.disabled=false;
      }
    });

    $$("[data-video-reply]").forEach(button=>{
      button.onclick=()=>{
        $("#videoCommentParent").value=button.dataset.videoReply;
        const comment=comments.find(c=>Number(c.id)===Number(button.dataset.videoReply));
        $("#videoReplyLabel").textContent=comment?"Replying to @User "+comment.author_id:"Replying to comment";
        $("#videoReplyCancel").hidden=false;
        $("#videoCommentForm textarea").focus();
      };
    });

    $("#videoReplyCancel").onclick=()=>{
      $("#videoCommentParent").value="";
      $("#videoReplyLabel").textContent="";
      $("#videoReplyCancel").hidden=true;
    };

    $$("[data-video-comment-delete]").forEach(button=>{
      button.onclick=async()=>{
        if(!confirm("Delete this comment?")) return;
        button.disabled=true;
        try{
          const response=await fetch(
            base+"/comments/"+Number(button.dataset.videoCommentDelete),
            {method:"DELETE",credentials:"include"}
          );
          const result=await response.json().catch(()=>({}));
          if(!response.ok) throw new Error(result.error||"Could not delete comment.");
          await loadVideoSocial(id);
        }catch(error){
          alert(error.message);
          button.disabled=false;
        }
      };
    });
  }catch(error){
    root.innerHTML=`<p class="sub">${esc(error.message)}</p>
      <button class="soft" id="videoSocialRetry">Retry</button>`;
    $("#videoSocialRetry")?.addEventListener("click",()=>loadVideoSocial(id));
  }
}

function playChannelVideo(id){
  const video=channelVideosData.find(v=>Number(v.id)===Number(id));
  if(!video) return;
  openVideoPlayer(video,video.is_short===true||video.is_short==="true");
}


function creatorAnalyticsNumber(value){
  return (Number(value)||0).toLocaleString();
}

function creatorAnalyticsContent(){
  const username=creatorChannelData?.channel?.username?.toLowerCase()||"";
  const data=creatorAnalyticsLoadedKey===username+":"+creatorAnalyticsDays&&
    creatorAnalyticsData?.period_days===creatorAnalyticsDays
    ? creatorAnalyticsData
    : null;

  const periodControl=`
    <div class="creator-analytics-toolbar">
      <div>
        <h2>Creator analytics</h2>
        <p class="sub">Performance overview for your creator channel.</p>
      </div>
      <div class="creator-analytics-actions">
        <select class="search" id="creatorAnalyticsDays" aria-label="Analytics period">
          <option value="7" ${creatorAnalyticsDays===7?"selected":""}>Last 7 days</option>
          <option value="30" ${creatorAnalyticsDays===30?"selected":""}>Last 30 days</option>
          <option value="90" ${creatorAnalyticsDays===90?"selected":""}>Last 90 days</option>
        </select>
        <button class="soft" type="button" id="creatorAnalyticsRefresh">Refresh</button>
      </div>
    </div>`;

  if(!data){
    const loading=creatorAnalyticsLoadingKey.endsWith(":"+creatorAnalyticsDays);
    return periodControl+`
      <section class="panel-card creator-analytics-message" aria-live="polite">
        ${loading
          ? "Loading your analytics…"
          : creatorAnalyticsError
            ? `${esc(creatorAnalyticsError)}`
            : "Analytics have not been loaded yet."}
        ${creatorAnalyticsError
          ? '<button class="soft" type="button" id="creatorAnalyticsRetry">Try again</button>'
          : ""}
      </section>`;
  }

  const audience=data.audience||{};
  const videos=data.videos||{};
  const live=data.livestream||{};
  const music=data.music||{};
  const daily=Array.isArray(audience.daily_new_followers)
    ? audience.daily_new_followers
    : [];
  const maximum=Math.max(1,...daily.map(item=>Number(item.count)||0));
  const chartBars=daily.map(item=>{
    const count=Math.max(0,Number(item.count)||0);
    const height=count>0?Math.max(3,Math.round(count/maximum*100)):2;
    return `<div class="creator-analytics-bar-wrap">
      <div class="creator-analytics-bar" style="height:${height}%"
        title="${esc(item.date)}: ${creatorAnalyticsNumber(count)} new followers"
        aria-label="${esc(item.date)}: ${creatorAnalyticsNumber(count)} new followers"></div>
    </div>`;
  }).join("");

  const topVideos=Array.isArray(videos.top)?videos.top:[];
  const topRows=topVideos.length
    ? `<div class="creator-analytics-top-list">${topVideos.map((video,index)=>`
        <div class="creator-analytics-top-row">
          <span class="creator-analytics-rank">${index+1}</span>
          <div class="creator-analytics-top-info">
            <b>${esc(video.title)}</b>
            <span class="sub">${video.is_short?"Short":Number(video.live_broadcast_id)>0?"Livestream replay":"Video"} · ${esc(video.visibility)}</span>
          </div>
          <strong>${creatorAnalyticsNumber(video.view_count)} views</strong>
        </div>
      `).join("")}</div>`
    : '<p class="sub">No processed videos yet.</p>';

  const notes=data.metric_notes||{};
  const dailyMusic=Array.isArray(music.daily_plays)?music.daily_plays:[];
  const maxMusicPlays=Math.max(1,...dailyMusic.map(item=>Number(item.count)||0));
  const musicChartBars=dailyMusic.map(item=>{
    const count=Math.max(0,Number(item.count)||0);
    const height=count>0?Math.max(3,Math.round(count/maxMusicPlays*100)):2;
    return `<div class="creator-analytics-bar-wrap">
      <div class="creator-analytics-bar" style="height:${height}%"
        title="${esc(item.date)}: ${creatorAnalyticsNumber(count)} qualified plays"
        aria-label="${esc(item.date)}: ${creatorAnalyticsNumber(count)} qualified plays"></div>
    </div>`;
  }).join("");

  const topMusicTracks=Array.isArray(music.top_tracks)?music.top_tracks:[];
  const musicTrackRows=topMusicTracks.length
    ? `<div class="creator-analytics-top-list">${topMusicTracks.map((track,index)=>`
        <div class="creator-analytics-top-row">
          <span class="creator-analytics-rank">${index+1}</span>
          <div class="creator-analytics-top-info">
            <b>${esc(track.title)}</b>
            <span class="sub">${esc(track.release_title)} · ${creatorAnalyticsNumber(track.unique_listeners)} unique listeners</span>
          </div>
          <strong>${creatorAnalyticsNumber(track.play_count)} plays</strong>
        </div>
      `).join("")}</div>`
    : '<p class="sub">No qualified track plays in this period yet.</p>';

  return periodControl+`
    <div class="creator-analytics-grid">
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Total subscribers</span>
        <strong>${creatorAnalyticsNumber(audience.followers_total)}</strong>
        <small>Current audience</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Current subscribers who joined</span>
        <strong>${creatorAnalyticsNumber(audience.new_followers)}</strong>
        <small>Selected calendar-day period</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Video views</span>
        <strong>${creatorAnalyticsNumber(videos.lifetime_views)}</strong>
        <small>Lifetime views</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Ready videos</span>
        <strong>${creatorAnalyticsNumber(videos.ready_count)}</strong>
        <small>${creatorAnalyticsNumber(videos.shorts_count)} Shorts</small>
      </article>
    </div>

    <section class="panel-card creator-analytics-panel">
      <div class="creator-analytics-panel-heading">
        <div>
          <h3>Subscriber growth</h3>
          <p class="sub">Current followers by follow date · ${creatorAnalyticsDays} calendar days</p>
        </div>
        <strong>${creatorAnalyticsNumber(audience.new_followers)}</strong>
      </div>
      <div class="creator-analytics-chart" role="img"
        aria-label="Current followers by follow date across ${creatorAnalyticsDays} calendar days">
        ${chartBars}
      </div>
      <div class="creator-analytics-chart-axis">
        <span>${esc(daily[0]?.date||"")}</span>
        <span>${esc(daily[daily.length-1]?.date||"")}</span>
      </div>
      ${notes.new_followers?`<p class="sub">${esc(notes.new_followers)}</p>`:""}
    </section>

    <section class="panel-card creator-analytics-panel">
      <h3>Top videos</h3>
      <p class="sub">Ranked by lifetime views</p>
      ${topRows}
      ${notes.video_views?`<p class="sub creator-analytics-note">${esc(notes.video_views)}</p>`:""}
    </section>

    <h3 class="creator-analytics-section-heading">Livestream performance</h3>
    <div class="creator-analytics-grid">
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Broadcasts started</span>
        <strong>${creatorAnalyticsNumber(live.broadcasts_started)}</strong>
        <small>Selected calendar-day period</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Chat messages</span>
        <strong>${creatorAnalyticsNumber(live.chat_messages)}</strong>
        <small>${creatorAnalyticsNumber(live.unique_chatters)} unique chatters</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Live reactions</span>
        <strong>${creatorAnalyticsNumber(live.reactions)}</strong>
        <small>${creatorAnalyticsNumber(live.unique_reactors)} unique reactors</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Qualified watch time</span>
        <strong>${creatorAnalyticsNumber(live.qualified_watch_minutes)} min</strong>
        <small>${creatorAnalyticsNumber(live.qualified_viewers)} qualified viewers</small>
      </article>
    </div>
    ${notes.qualified_watch_minutes?`<p class="sub creator-analytics-note">${esc(notes.qualified_watch_minutes)}</p>`:""}

    <h3 class="creator-analytics-section-heading">Music performance</h3>
    <div class="creator-analytics-grid">
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Qualified plays</span>
        <strong>${creatorAnalyticsNumber(music.qualified_plays)}</strong>
        <small>Selected ${creatorAnalyticsDays}-day period</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Unique listeners</span>
        <strong>${creatorAnalyticsNumber(music.unique_listeners)}</strong>
        <small>Signed-in listeners</small>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Lifetime qualified plays</span>
        <strong>${creatorAnalyticsNumber(music.lifetime_qualified_plays)}</strong>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Published releases</span>
        <strong>${creatorAnalyticsNumber(music.published_releases)}</strong>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Ready audio tracks</span>
        <strong>${creatorAnalyticsNumber(music.ready_tracks)}</strong>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Music videos</span>
        <strong>${creatorAnalyticsNumber(music.ready_music_videos)}</strong>
      </article>
      <article class="panel-card creator-analytics-stat">
        <span class="sub">Music-video views</span>
        <strong>${creatorAnalyticsNumber(music.music_video_lifetime_views)}</strong>
        <small>Lifetime views</small>
      </article>
    </div>

    <section class="panel-card creator-analytics-panel">
      <div class="creator-analytics-panel-heading">
        <div>
          <h3>Daily qualified plays</h3>
          <p class="sub">Tracks reaching the listening threshold · ${creatorAnalyticsDays} calendar days</p>
        </div>
        <strong>${creatorAnalyticsNumber(music.qualified_plays)}</strong>
      </div>
      <div class="creator-analytics-chart" role="img"
        aria-label="Daily qualified music plays over ${creatorAnalyticsDays} calendar days">
        ${musicChartBars}
      </div>
      <div class="creator-analytics-chart-axis">
        <span>${esc(dailyMusic[0]?.date||"")}</span>
        <span>${esc(dailyMusic[dailyMusic.length-1]?.date||"")}</span>
      </div>
      ${notes.music_plays?`<p class="sub creator-analytics-note">${esc(notes.music_plays)}</p>`:""}
    </section>

    <section class="panel-card creator-analytics-panel">
      <h3>Top tracks</h3>
      <p class="sub">Ranked by qualified plays during this period</p>
      ${musicTrackRows}
    </section>
  `;
}

async function loadCreatorAnalytics(force=false){
  const username=creatorChannelData?.channel?.username||"";
  const own=!!authUser&&username&&
    authUser.username.toLowerCase()===username.toLowerCase();
  if(!own) return;

  const days=creatorAnalyticsDays;
  const key=username.toLowerCase()+":"+days;

  if(!force&&(creatorAnalyticsLoadedKey===key||
     creatorAnalyticsFailedKey===key||
     creatorAnalyticsLoadingKey===key)){
    return;
  }

  const requestId=++creatorAnalyticsRequestId;
  creatorAnalyticsLoadingKey=key;
  creatorAnalyticsError="";

  try{
    const response=await fetch(
      API_BASE+"/v1/creator/analytics?days="+days,
      {credentials:"include",cache:"no-store"}
    );
    const result=await response.json().catch(()=>({}));
    if(!response.ok){
      throw new Error(result.error||"Could not load creator analytics.");
    }

    if(requestId!==creatorAnalyticsRequestId) return;

    creatorAnalyticsData=result;
    creatorAnalyticsLoadedKey=key;
    creatorAnalyticsFailedKey="";
  }catch(error){
    if(requestId!==creatorAnalyticsRequestId) return;
    creatorAnalyticsError=error.message||"Could not load creator analytics.";
    creatorAnalyticsFailedKey=key;
  }finally{
    if(requestId===creatorAnalyticsRequestId){
      creatorAnalyticsLoadingKey="";
      if(tab==="Channel"&&creatorChannelSection==="Analytics"){
        render();
      }
    }
  }
}

function creatorChannelPage(){
  const d=creatorChannelData;
  if(!d?.channel) return '<div class="empty">No channel selected.</div>';

  const p=d.channel, profile=d.profile||{};
  const own=!!authUser &&
    authUser.username.toLowerCase()===p.username.toLowerCase();

  const frameClass=cosmeticStyleClass(p.avatar_frame_style);
  const bannerClass=cosmeticStyleClass(p.profile_banner_style);
  const themeClass=profileThemeClass(p);
  const profileFxClass=profileEffectClass(p);
  const avatar=`<div class="channel-avatar-wrap ${frameClass}">
    ${p.avatar_url
      ? `<img class="channel-avatar" src="${esc(p.avatar_url)}" alt="">`
      : `<div class="channel-avatar channel-avatar-fallback">${esc((p.display_name||p.username).slice(0,1).toUpperCase())}</div>`}
    ${avatarDecorationMarkup(p)}
    ${p.profile_badge_icons
      ? `<span class="channel-avatar-badges">${esc(p.profile_badge_icons)}</span>`
      : ""}
  </div>`;
  const nameplate=socialNameplateMarkup(p);

  const sections=own
    ? ["Posts","Videos","Live","Music","Games","Gaming Activity","My Cosmetics","Analytics","About"]
    : ["Posts","Videos","Live","Music","Games","Gaming Activity","About"];
  let content="";

  if(creatorChannelSection==="Posts"){
    content=d.posts?.length
      ? d.posts.map(postCard).join("")
      : '<div class="empty">No posts published yet.</div>';
  }

  if(creatorChannelSection==="Videos"){
    const videoKey=channelVideoKey();
    const own=videoKey.endsWith(":owner");
    if(channelVideosKey!==videoKey && !channelVideosLoading){
      content='<div class="empty">Loading videos…</div>';
    }else{
      content=channelVideosContent(own);
    }
  }

  if(creatorChannelSection==="Live"){
    content='<div class="empty"><h3>Not live</h3><p>Livestreaming will appear here when the streaming service is ready.</p></div>';
  }

  if(creatorChannelSection==="Music"){
    const musicVideos = d.music_videos || [];

    channelVideosData = musicVideos.map(v => ({
      id: Number(v.video_id),
      user_id: Number(v.artist_id),
      title: v.title,
      description: v.description || "",
      duration_ms: v.duration_ms,
      is_short: false,
      view_count: Number(v.view_count) || 0,
      visibility: v.visibility,
      status: v.status
    }));

    const musicVideoCards = musicVideos.length
      ? `<h3 class="music-video-channel-heading">Music videos</h3>
         <div class="discovery-video-grid">${musicVideos.map(v => `
           <article class="discovery-video-card">
             <button class="discovery-video-open" data-video-play="${Number(v.video_id)}" aria-label="Play ${esc(v.title)}">
               <img class="discovery-video-poster" src="${API_BASE}/v1/videos/${Number(v.video_id)}/poster" alt="" loading="lazy">
               <span class="discovery-video-play">▶</span>
               <span class="discovery-video-type">MUSIC VIDEO</span>
             </button>
             <div class="discovery-video-info">
               <strong>${esc(v.title)}</strong>
               <small>${Number(v.view_count||0).toLocaleString()} views</small>
               <button class="soft" type="button" data-add-playlist-content data-content-type="music_video" data-content-id="${Number(v.id)}">＋ Add to playlist</button>
             </div>
           </article>
         `).join("")}</div>`
      : '<div class="empty">No public music videos yet.</div>';

    const releaseCards = d.releases?.length
      ? `<div class="channel-release-grid">${d.releases.map(r=>{
          const cover=r.cover_url
            ? `<img class="channel-release-cover" src="${API_BASE}${esc(r.cover_url)}" alt="">`
            : '<div class="channel-release-cover channel-release-placeholder">♫</div>';
          const tracks = r.tracks || [];
          const trackRows = tracks.length
            ? `<div class="channel-release-tracks">${tracks.map(t => `
                <div class="music-track">
                  <div class="music-track-number">${Number(t.disc_number)||1}.${Number(t.track_number)||0}</div>
                  <div class="music-track-info">
                    <b>${esc(t.title)}</b>
                    <small>${esc((t.source_format||"audio").toUpperCase())} · ${t.duration_ms ? (t.duration_ms/1000).toFixed(1)+" sec" : "Duration unavailable"}</small>
                  </div>
                  <span class="music-status ready">Ready</span>
                  <button class="soft" type="button" data-add-playlist-content data-content-type="track" data-content-id="${Number(t.id)}">＋ Playlist</button>
                </div>
              `).join("")}</div>`
            : '<p class="sub">No ready tracks in this release yet.</p>';
          return `<article class="panel-card channel-release">
            ${cover}<b>${esc(r.title)}</b>
            <p class="sub">${esc(r.release_type)} · ${Number(r.track_count)||0} tracks</p>
            <p>${esc(r.description||"")}</p>
            ${trackRows}
          </article>`;
        }).join("")}</div>`
      : '<div class="empty">No public audio releases yet.</div>';

    content = musicVideoCards +
      '<h3 class="music-video-channel-heading">Audio releases</h3>' +
      releaseCards;
  }


  if(creatorChannelSection==="Games"){
    const key = channelGamesKey();

    if(channelGamesLoadedKey!==key && channelGamesLoadingKey!==key){
      content='<div class="empty">Loading creator games…</div>';
    }else if(channelGamesError){
      content=`<div class="empty">${esc(channelGamesError)}
        <button class="soft" id="channelGamesRetry">Retry</button></div>`;
    }else if(channelGamesLoadingKey===key){
      content='<div class="empty">Loading creator games…</div>';
    }else{
      content=channelGamesData.length
        ? `<div class="games-grid">${channelGamesData.map(channelGameCard).join("")}</div>`
        : '<div class="empty">No public games published yet.</div>';
    }
  }

  if(creatorChannelSection==="Gaming Activity"){
    content=channelGamesActivityContent(own);
  }

  if(creatorChannelSection==="Analytics"&&own){
    content=creatorAnalyticsContent();
  }

  if(creatorChannelSection==="My Cosmetics" && own){
    content=renderProfileCosmetics();
  }

  if(creatorChannelSection==="About"){
    content=`<section class="panel-card">
      <h3>About ${esc(p.display_name)}</h3>
      <p class="channel-about-bio">${esc(p.bio||"No bio yet.")}</p>
      ${d.music_artist?`<div class="channel-artist">
        <b>Music artist</b>
        <p>${esc(d.music_artist.artist_name)}</p>
        <p>${esc(d.music_artist.bio||"")}</p>
      </div>`:""}
    </section>`;
  }

  const action=own
    ? '<button class="soft" id="channelEditProfile">Edit profile</button>'
    : authUser
      ? `<button class="primary" id="channelFollow">${
          profile.is_following?"Subscribed":"Subscribe"
        }</button>`
      : '<button class="soft" id="channelSignIn">Sign in to subscribe</button>';

  return `<section class="creator-channel ${themeClass} ${profileFxClass}">
    <div class="channel-banner ${bannerClass}">
      ${p.banner_url
        ? `<img class="channel-banner-image" src="${esc(API_BASE + p.banner_url)}" alt="Profile banner">`
        : ""}
    </div>
    <div class="channel-identity">
      ${avatar}
      <div class="channel-identity-text">
        <h1 class="${profileNameClass(p)}" style="${profileNameStyle(p)}">${esc(p.display_name)}</h1>${nameplate}
        <p class="sub">@${esc(p.username)}</p>
      </div>
      <div class="channel-identity-action">${action}</div>
    </div>
    <p class="channel-bio">${esc(p.bio||"Welcome to this creator channel.")}</p>
    <div class="profile-counts">
      <span><b>${p.follower_count}</b> subscribers</span>
      <span><b>${p.following_count}</b> following</span>
    </div>
    <div class="tabs channel-tabs">
      ${sections.map(name=>`<button class="tab ${
        creatorChannelSection===name?"active":""
      }" data-channel-tab="${name}">${name}</button>`).join("")}
    </div>
    <div class="channel-content">${content}</div>
  </section>`;
}

function showEditProfile(profile){
  modal(`<button class="modal-close" id="profileEditClose">×</button>
    <h2>Edit profile</h2>
    <form id="profileEditForm">
      <label class="sub" for="profileDisplayName">Display name</label>
      <input class="search" id="profileDisplayName" maxlength="60" required
        value="${esc(profile.display_name)}" style="width:100%;margin:7px 0 14px">
      <label class="sub" for="profileBio">Bio</label>
      <textarea class="search" id="profileBio" maxlength="280"
        style="width:100%;min-height:100px;margin:7px 0 14px">${esc(profile.bio||"")}</textarea>
      <label class="sub" for="profileAvatar">Avatar image URL (HTTPS)</label>
      <input class="search" id="profileAvatar" type="url" maxlength="2048"
        placeholder="https://example.com/avatar.jpg"
        value="${esc(profile.avatar_url||"")}" style="width:100%;margin:7px 0">
      <div class="profile-banner-upload">
        <label class="sub" for="profileBannerFile">Profile banner image</label>
        <input class="search" id="profileBannerFile" type="file"
          accept="image/jpeg,image/png,image/webp,.jpg,.jpeg,.png,.webp">
        <small class="sub">JPEG, PNG or WebP · maximum 8 MiB.</small>
        <button class="soft" type="button" id="profileBannerUpload">Upload banner</button>
        <p class="sub" id="profileBannerFeedback" role="status"></p>
      </div>
      <p class="sub" id="profileEditError" role="alert"></p>
      <button class="primary" id="profileSave" type="submit">Save profile</button>
    </form>`);
  $("#profileEditClose").onclick=()=>openProfile(profile.username);

  $("#profileBannerUpload")?.addEventListener("click", async event => {
    const button = event.currentTarget;
    const feedback = $("#profileBannerFeedback");
    const file = $("#profileBannerFile")?.files?.[0];

    if (!file) {
      feedback.textContent = "Choose an image first.";
      return;
    }
    if (file.size === 0 || file.size > 8 * 1024 * 1024) {
      feedback.textContent = "Choose a non-empty image no larger than 8 MiB.";
      return;
    }

    button.disabled = true;
    button.textContent = "Uploading…";
    feedback.textContent = "";

    try {
      const body = new FormData();
      body.append("file", file);
      const result = await gamesApi("/v1/profile/banner", {
        method: "POST",
        body
      });

      profile.banner_url = result.banner_url;
      if (creatorChannelData?.channel?.username?.toLowerCase() ===
          profile.username?.toLowerCase()) {
        creatorChannelData.channel.banner_url = result.banner_url;
      }

      feedback.textContent = "Banner uploaded successfully.";
      render();
    } catch (error) {
      feedback.textContent = error.message || "Banner upload failed.";
    } finally {
      button.disabled = false;
      button.textContent = "Upload banner";
    }
  });

  $("#profileEditForm").addEventListener("submit",async event=>{
    event.preventDefault();
    const button=$("#profileSave");
    const errorBox=$("#profileEditError");
    button.disabled=true;
    button.textContent="Saving…";
    errorBox.textContent="";
    try{
      const response=await fetch(API_BASE + "/v1/profile",{
        method:"PUT",
        credentials:"include",
        headers:{"Content-Type":"application/json","Accept":"application/json"},
        body:JSON.stringify({
          display_name:$("#profileDisplayName").value,
          bio:$("#profileBio").value,
          avatar_url:$("#profileAvatar").value.trim()||null
        })
      });
      const result=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(result.error||"Could not save profile.");
      await refreshMyAvatar();
      if(tab==="Home") render();
      openProfile(profile.username);
    }catch(error){
      errorBox.textContent=error.message;
      button.disabled=false;
      button.textContent="Save profile";
    }
  });
}


function updateNotificationBadge(){
  const badge=$("#notificationCount");
  if(!badge) return;
  badge.textContent=unreadNotificationCount>99?"99+":String(unreadNotificationCount);
  badge.hidden=unreadNotificationCount<1;
}

async function loadNotifications(){
  if(!authUser){
    unreadNotificationCount=0;
    updateNotificationBadge();
    return [];
  }

  try{
    const response=await fetch(API_BASE + "/v1/notifications",{
      credentials:"include",
      headers:{"Accept":"application/json"},
      cache:"no-store"
    });
    if(!response.ok) throw new Error("Could not load notifications.");
    const data=await response.json();
    unreadNotificationCount=Number(data.unread_count)||0;
    updateNotificationBadge();
    return data.notifications||[];
  }catch(error){
    console.warn("Could not load notifications:",error);
    return [];
  }
}


async function openNotificationPost(postId, commentId=null){
  closeModal();

  try{
    const response=await fetch(
      `${API_BASE}/v1/posts/${encodeURIComponent(postId)}`,
      {
        method:"GET",
        credentials:"include",
        headers:{"Accept":"application/json"},
        cache:"no-store"
      }
    );

    const data=await response.json().catch(()=>({}));
    if(!response.ok){
      if(response.status===404){
        go("Home");
        modal(`<button class="modal-close" id="missingPostClose">×</button>
          <h2>Post unavailable</h2>
          <p class="sub">This post may have been deleted or is no longer available.</p>`);
        $("#missingPostClose").onclick=closeModal;
        return;
      }
      throw new Error(data.error||"Could not open this post.");
    }

    const post={...data,_server:true};

    // Make the requested post available to the Home feed, even when
    // it is outside the normal Following feed.
    followingPosts=[
      post,
      ...followingPosts.filter(item=>Number(item.id)!==Number(postId))
    ];
    followingFeedError="";
    followingFeedLoading=false;
    feed="Following";

    go("Home");

    requestAnimationFrame(()=>{
      const target=document.getElementById("post"+postId);

      // Highlight the post when it is present, but don't let a missing
      // post element prevent the requested conversation from opening.
      if(target){
        target.scrollIntoView({behavior:"smooth",block:"center"});
        target.classList.add("notification-target");

        window.setTimeout(()=>{
          target.classList.remove("notification-target");
        },3000);
      }

      if(commentId){
        openPostComments(Number(postId),Number(commentId));
      }
    });
  }catch(error){
    console.warn("Could not open notification post:",error);
    go("Home");
    modal(`<button class="modal-close" id="postOpenErrorClose">×</button>
      <h2>Couldn't open post</h2>
      <p class="sub">${esc(error.message||"Please try again.")}</p>`);
    $("#postOpenErrorClose").onclick=closeModal;
  }
}


async function showNotificationPreferences() {
  if (!authUser) {
    showAuthModal("login");
    return;
  }

  let preferences;
  try {
    const response = await fetch(API_BASE + "/v1/notifications/preferences", {
      credentials: "include",
      headers: {"Accept": "application/json"},
      cache: "no-store"
    });
    const data = await response.json().catch(() => ({}));
    if (!response.ok) {
      throw new Error(data.error || "Could not load notification preferences.");
    }
    preferences = data;
  } catch (error) {
    modal(`<button class="modal-close" id="notificationPrefsClose">×</button>
      <h2>Notification preferences</h2>
      <p class="note">${esc(error.message || "Could not load preferences.")}</p>`);
    $("#notificationPrefsClose").onclick = closeModal;
    return;
  }

  const groups = [
    {
      title: "Social activity",
      description: "Updates when people interact with your posts or profile.",
      items: [
        ["social_follow", "New followers"],
        ["social_like", "Likes on your posts"],
        ["social_repost", "Reposts"],
        ["social_comment", "Comments on your posts"],
        ["social_reply", "Replies to your comments"],
        ["social_quote", "Posts quoting your posts"]
      ]
    },
    {
      title: "Livestream activity",
      description: "Updates about broadcasts and viewer reminders.",
      items: [
        ["live_reminder", "Broadcasts I've set reminders for"],
        ["live_now", "A broadcast I set a reminder for goes live"],
        ["live_rescheduled", "A scheduled broadcast is rescheduled"],
        ["live_cancelled", "A scheduled broadcast is cancelled"]
      ]
    }
  ];

  const fields = groups.map(group => `
    <section class="notification-pref-group">
      <h3>${esc(group.title)}</h3>
      <p class="sub">${esc(group.description)}</p>
      ${group.items.map(([key, label]) => `
        <label class="notification-pref-row">
          <span>${esc(label)}</span>
          <input type="checkbox" name="${key}" ${preferences[key] ? "checked" : ""}>
        </label>
      `).join("")}
    </section>
  `).join("");

  modal(`<button class="modal-close" id="notificationPrefsClose">×</button>
    <h2>Notification preferences</h2>
    <p class="sub">Choose which notifications you receive. Changes apply to new notifications.</p>
    <form id="notificationPrefsForm">
      ${fields}
      <p id="notificationPrefsMessage" class="sub" role="status"></p>
      <div class="notification-pref-actions">
        <button type="button" class="soft" id="notificationPrefsBack">Back</button>
        <button type="submit" class="primary" id="notificationPrefsSave">Save preferences</button>
      </div>
    </form>`);

  $("#notificationPrefsClose").onclick = closeModal;
  $("#notificationPrefsBack").onclick = showNotifications;

  $("#notificationPrefsForm").addEventListener("submit", async event => {
    event.preventDefault();

    const form = event.currentTarget;
    const button = $("#notificationPrefsSave");
    const message = $("#notificationPrefsMessage");
    const body = {};

    for (const group of groups) {
      for (const [key] of group.items) {
        body[key] = form.elements[key].checked;
      }
    }

    button.disabled = true;
    message.textContent = "Saving preferences…";

    try {
      const response = await fetch(API_BASE + "/v1/notifications/preferences", {
        method: "PUT",
        credentials: "include",
        headers: {
          "Accept": "application/json",
          "Content-Type": "application/json"
        },
        body: JSON.stringify(body)
      });
      const result = await response.json().catch(() => ({}));
      if (!response.ok) {
        throw new Error(result.error || "Could not save notification preferences.");
      }

      message.textContent = "Preferences saved.";
      button.textContent = "Saved";
    } catch (error) {
      message.textContent = error.message || "Could not save preferences.";
      button.disabled = false;
    }
  });
}

async function showNotifications(){
  if(!authUser){
    showAuthModal("login");
    return;
  }

  const rows=await loadNotifications();
  const labels={
    follow:"started following you",
    like:"liked your post",
    repost:"reposted your post",
    comment:"commented on your post",
    reply:"replied to your comment",
    quote:"quoted your post",
    live_reminder:"has a broadcast starting soon",
    live_now:"is live now",
    live_rescheduled:"rescheduled a broadcast",
    live_cancelled:"cancelled a scheduled broadcast",
    game_invite:"invited you to play",
    game_invite_accepted:"accepted your game invitation",
    game_invite_declined:"declined your game invitation"
  };

  const content=rows.length?rows.map(item=>`
    <div class="notification-item ${item.read_at?"":"unread"}">
      <div class="notification-copy">
        <button class="notification-actor" data-notification-profile="${esc(item.actor_username)}">${esc(item.actor_display_name||item.actor_username)}</button>
        ${esc(labels[item.kind]||"interacted with you")}
        ${item.game_title ? `<div class="notification-date">Game: ${esc(item.game_title)}</div>` : ""}
        <div class="notification-date">${esc(item.created_at||"")}</div>
        ${item.kind === "live_rescheduled" && item.live_scheduled_at
          ? `<div class="notification-date">New time: ${esc(formatLiveSchedule(item.live_scheduled_at))}</div>`
          : item.kind === "live_cancelled" && item.live_scheduled_at
            ? `<div class="notification-date">Original time: ${esc(formatLiveSchedule(item.live_scheduled_at))}</div>`
            : ""}
      </div>
      ${item.kind==="game_invite" && item.game_invitation_id && item.game_invitation_status==="pending"
        ? `<div class="game-invite-notification-actions">
            <button class="primary" data-notification-game-response="${Number(item.game_invitation_id)}" data-response="accepted">Accept</button>
            <button class="soft" data-notification-game-response="${Number(item.game_invitation_id)}" data-response="declined">Decline</button>
          </div>`
        : item.live_broadcast_id && ["live_now","live_reminder","live_rescheduled"].includes(item.kind)
        ? `<button class="soft" data-notification-live="${Number(item.live_broadcast_id)}" data-notification-live-kind="${esc(item.kind)}" data-notification-live-title="${esc(item.live_title || "Live broadcast")}">${item.kind === "live_now" ? "Watch live" : "View schedule"}</button>`
        : item.post_id
          ? `<button class="soft notification-post" data-notification-post="${Number(item.post_id)}" data-notification-comment="${Number(item.comment_id||0)}">View post</button>`
          : ""}
    </div>`).join(""):`<p class="sub notification-empty">You're all caught up. No new notifications.</p>`;

  modal(`<button class="modal-close" id="closeNotifications">×</button>
    <div class="notification-modal-head">
      <h2>Notifications</h2>
      <div class="notification-modal-actions">
        ${unreadNotificationCount > 0
          ? '<button class="soft" id="markNotificationsRead">Mark all read</button>'
          : ''}
        <button class="soft" id="notificationPreferencesOpen">Preferences</button>
      </div>
    </div>
    <div class="notification-list">${content}</div>`);

  $("#closeNotifications").onclick=closeModal;
  $("#notificationPreferencesOpen").onclick=showNotificationPreferences;

  $("#markNotificationsRead")?.addEventListener("click", async buttonEvent => {
    const button = buttonEvent.currentTarget;
    button.disabled = true;

    try {
      const response = await fetch(API_BASE + "/v1/notifications/read", {
        method: "POST",
        credentials: "include",
        headers: {"Accept": "application/json"}
      });
      if (!response.ok) throw new Error("Could not mark notifications read.");

      unreadNotificationCount = 0;
      updateNotificationBadge();
      $$(".notification-item.unread").forEach(item => {
        item.classList.remove("unread");
      });
      button.remove();
    } catch (error) {
      console.warn("Could not mark notifications read:", error);
      button.disabled = false;
      alert(error.message || "Could not mark notifications read.");
    }
  });

  $$("[data-notification-profile]").forEach(button=>{
    button.onclick=()=>{
      const username=button.dataset.notificationProfile;
      closeModal();
      openProfile(username);
    };
  });

  $$("[data-notification-post]").forEach(button=>{
    button.onclick=()=>{
      const postId=Number(button.dataset.notificationPost);
      const commentId=Number(button.dataset.notificationComment)||null;
      openNotificationPost(postId,commentId);
    };
  });

  $$("[data-notification-live]").forEach(button => {
    button.onclick = () => {
      const broadcastId = Number(button.dataset.notificationLive);
      const kind = button.dataset.notificationLiveKind;
      const title = button.dataset.notificationLiveTitle || "Live broadcast";
      if (!Number.isSafeInteger(broadcastId) || broadcastId <= 0) return;

      closeModal();
      if (kind === "live_now") {
        watchLiveBroadcast(broadcastId, title);
      } else {
        tab = "Live";
        liveLoaded = false;
        render();
      }
    };
  });

  $$("[data-notification-game-response]").forEach(button => {
    button.onclick = async () => {
      button.disabled = true;
      try {
        await gamesApi(
          `/v1/game-social/invitations/${Number(button.dataset.notificationGameResponse)}/respond`,
          {
            method: "POST",
            headers: {"Content-Type":"application/json"},
            body: JSON.stringify({response: button.dataset.response})
          }
        );
        await showNotifications();
      } catch (error) {
        alert(error.message);
        button.disabled = false;
      }
    };
  });

}


async function showAuthenticatorSettings(notice=""){
  if(!authUser){
    showAuthModal("login");
    return;
  }

  modal(`<h2>Authenticator protection</h2>
    <p class="sub">Loading your account security status…</p>`);

  try{
    const response=await fetch(API_BASE + "/v1/auth/totp/status",{
      method:"GET",
      credentials:"include",
      headers:{"Accept":"application/json"},
      cache:"no-store"
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not load authenticator status.");
    renderAuthenticatorSettings(data,notice);
  }catch(error){
    modal(`<button class="modal-close" id="totpSettingsClose">×</button>
      <h2>Authenticator protection</h2>
      <p class="sub" role="alert">${esc(error.message)}</p>
      <button class="primary" id="totpSettingsRetry">Try again</button>`);
    $("#totpSettingsClose").onclick=closeModal;
    $("#totpSettingsRetry").onclick=()=>showAuthenticatorSettings();
  }
}

function renderAuthenticatorSettings(status,notice=""){
  const enabled=Boolean(status.enabled);
  const remaining=Math.max(0,Number(status.recovery_codes_remaining)||0);

  modal(`<button class="modal-close" id="totpSettingsClose">×</button>
    <h2>Authenticator protection</h2>
    <p class="sub">Require a time-based code from an authenticator app when signing in.</p>
    ${notice?`<p class="note" role="status">${esc(notice)}</p>`:""}
    <div class="totp-status">
      <strong>${enabled?"Enabled":"Not enabled"}</strong>
      <p class="sub">${enabled
        ? `${remaining} recovery code${remaining===1?"":"s"} remaining. Each recovery code can be used once.`
        : "Your account currently uses password-only sign-in."}</p>
    </div>
    ${enabled?`
      <form id="totpDisableForm">
        <h3>Disable authenticator protection</h3>
        <p class="sub">Confirm your account password and enter a current authenticator code or an unused recovery code.</p>
        <input class="search" id="totpDisablePassword" type="password"
          autocomplete="current-password" maxlength="128" required
          placeholder="Account password" style="width:100%;margin:8px 0">
        <input class="search totp-code-input" id="totpDisableCode" type="text"
          inputmode="text" autocomplete="one-time-code" autocapitalize="characters"
          spellcheck="false" maxlength="64" required
          placeholder="Authenticator or recovery code" style="width:100%;margin:8px 0">
        <p id="totpDisableError" class="sub" role="alert"></p>
        <button class="primary" id="totpDisableSubmit" type="submit">Disable authenticator</button>
      </form>
    `:`
      <form id="totpSetupForm">
        <h3>Set up an authenticator app</h3>
        <p class="sub">Confirm your password to generate a setup key. You will then enter the code shown by your authenticator app.</p>
        <input class="search" id="totpSetupPassword" type="password"
          autocomplete="current-password" maxlength="128" required
          placeholder="Account password" style="width:100%;margin:8px 0">
        <p id="totpSetupError" class="sub" role="alert"></p>
        <button class="primary" id="totpSetupSubmit" type="submit">Generate setup key</button>
      </form>
    `}
    <button class="soft" id="totpSettingsBack" type="button" style="margin-top:12px">Back to settings</button>`);

  $("#totpSettingsClose").onclick=closeModal;
  $("#totpSettingsBack").onclick=showSettings;

  if(enabled){
    $("#totpDisableForm").onsubmit=async event=>{
      event.preventDefault();
      const button=$("#totpDisableSubmit");
      const errorBox=$("#totpDisableError");
      button.disabled=true;
      button.textContent="Disabling…";
      errorBox.textContent="";

      try{
        const response=await fetch(API_BASE + "/v1/auth/totp/disable",{
          method:"POST",
          credentials:"include",
          headers:{
            "Content-Type":"application/json",
            "X-Katzbox-Client":"web"
          },
          body:JSON.stringify({
            password:$("#totpDisablePassword").value,
            code:$("#totpDisableCode").value.trim()
          })
        });
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"Could not disable authenticator protection.");
        await showAuthenticatorSettings(data.message||"Authenticator protection disabled.");
      }catch(error){
        errorBox.textContent=error.message;
        button.disabled=false;
        button.textContent="Disable authenticator";
      }
    };
  }else{
    $("#totpSetupForm").onsubmit=async event=>{
      event.preventDefault();
      const button=$("#totpSetupSubmit");
      const errorBox=$("#totpSetupError");
      button.disabled=true;
      button.textContent="Generating…";
      errorBox.textContent="";

      try{
        const response=await fetch(API_BASE + "/v1/auth/totp/setup",{
          method:"POST",
          credentials:"include",
          headers:{
            "Content-Type":"application/json",
            "X-Katzbox-Client":"web"
          },
          body:JSON.stringify({password:$("#totpSetupPassword").value})
        });
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"Could not generate an authenticator setup key.");
        if(typeof data.secret!=="string" || !data.secret){
          throw new Error("The server did not return an authenticator setup key.");
        }
        showAuthenticatorEnrollment(data);
      }catch(error){
        errorBox.textContent=error.message;
        button.disabled=false;
        button.textContent="Generate setup key";
      }
    };
  }
}

function showAuthenticatorEnrollment(data){
  modal(`<button class="modal-close" id="totpEnrollmentClose">×</button>
    <h2>Connect your authenticator</h2>
    <p class="sub">In your authenticator app, add an account manually and enter this setup key.</p>
    <div class="totp-manual-details">
      <p class="sub">Your setup key</p>
      <code class="totp-secret">${esc(data.secret)}</code>
      <p class="sub">Choose time-based one-time password (TOTP), SHA-1, 6 digits, and a 30-second period.</p>
    </div>
    <form id="totpConfirmForm">
      <label class="sub" for="totpConfirmCode">Enter the current six-digit code from your app</label>
      <input class="search totp-code-input" id="totpConfirmCode"
        type="text" inputmode="numeric" autocomplete="one-time-code"
        pattern="[0-9]{6}" minlength="6" maxlength="6" required
        placeholder="000000" style="width:100%;margin:8px 0">
      <p id="totpConfirmError" class="sub" role="alert"></p>
      <button class="primary" id="totpConfirmSubmit" type="submit">Confirm and enable</button>
    </form>
    <button class="soft" id="totpEnrollmentCancel" type="button" style="margin-top:12px">Cancel setup</button>`);

  $("#totpEnrollmentClose").onclick=closeModal;
  $("#totpEnrollmentCancel").onclick=()=>showAuthenticatorSettings();

  $("#totpConfirmForm").onsubmit=async event=>{
    event.preventDefault();
    const button=$("#totpConfirmSubmit");
    const errorBox=$("#totpConfirmError");
    button.disabled=true;
    button.textContent="Confirming…";
    errorBox.textContent="";

    try{
      const response=await fetch(API_BASE + "/v1/auth/totp/confirm",{
        method:"POST",
        credentials:"include",
        headers:{
          "Content-Type":"application/json",
          "X-Katzbox-Client":"web"
        },
        body:JSON.stringify({code:$("#totpConfirmCode").value.trim()})
      });
      const result=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(result.error||"The authenticator code could not be verified.");
      showTotpRecoveryCodes(result.recovery_codes||[]);
    }catch(error){
      errorBox.textContent=error.message;
      button.disabled=false;
      button.textContent="Confirm and enable";
    }
  };

  $("#totpConfirmCode").focus();
}

function showTotpRecoveryCodes(codes){
  const safeCodes=Array.isArray(codes)?codes.map(String):[];

  modal(`<h2>Save your recovery codes</h2>
    <p class="note" role="alert">Authenticator protection is enabled. Save these codes somewhere secure. Each code works once, and they will not be shown again.</p>
    ${safeCodes.length?`
      <ol class="totp-recovery-list">
        ${safeCodes.map(code=>`<li><code>${esc(code)}</code></li>`).join("")}
      </ol>
    `:`<p class="sub" role="alert">The server did not return recovery codes. Check your account status before signing out.</p>`}
    <button class="primary" id="totpRecoveryDone">I've saved my recovery codes</button>`);

  $("#totpRecoveryDone").onclick=()=>showAuthenticatorSettings(
    "Authenticator protection is enabled."
  );
}

async function signOutAccount(){
  if(!authUser) return;

  try{
    await fetch(API_BASE + "/v1/auth/logout",{
      method:"POST",
      credentials:"include"
    });
  }catch(error){
    console.warn("Sign-out request failed:",error);
  }

  authUser=null;
  unreadNotificationCount=0;
  updateNotificationBadge();
  serverLikedIds=new Set();
  serverSavedIds=new Set();
  serverRepostedIds=new Set();
  serverSavedPosts=[];
  followingPosts=[];
  followingFeedError="";
  updateSidebarProfile();
  closeModal();
  if(tab==="Home") render();
}

function showAccount(){
  showSettings();
}

async function loadSocialState(){
  serverLikedIds=new Set();
  serverSavedIds=new Set();
  serverRepostedIds=new Set();
  serverSavedPosts=[];
  if(!authUser) return;

  try{
    const [stateResponse,savedResponse]=await Promise.all([
      fetch(API_BASE + "/v1/social/state",{
        credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"
      }),
      fetch(API_BASE + "/v1/saved",{
        credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"
      })
    ]);

    if(stateResponse.ok){
      const state=await stateResponse.json();
      serverLikedIds=new Set((state.liked||[]).map(Number));
      serverSavedIds=new Set((state.saved||[]).map(Number));
      serverRepostedIds=new Set((state.reposted||[]).map(Number));
    }
    if(savedResponse.ok){
      const rows=await savedResponse.json();
      serverSavedPosts=rows.map(post=>({
        ...post,
        _server:true,
        time:post.time||"saved",
        avatar:post.name?.charAt(0)||"K",
        likes:post.likes||0,
        replies:post.replies||0
      }));
    }
  }catch(error){
    console.warn("Could not load social interaction state:",error);
  }
}

function updatePostEverywhere(postId, changes){
  for(const list of [posts,followingPosts,serverSavedPosts]){
    const item=list.find(post=>Number(post.id)===Number(postId));
    if(item) Object.assign(item,changes);
  }
}

function renderComments(comments, parentId=null, depth=0){
  return comments
    .filter(comment=>(comment.parent_id??null)===(parentId??null))
    .map(comment=>`
      <div class="comment" id="comment${Number(comment.id)}" style="margin-left:${Math.min(depth,5)*16}px">
        <b>${esc(comment.display_name||comment.username)}</b>
        <p>${esc(comment.body)}</p>
        <button class="soft" data-reply="${comment.id}">Reply</button>
        ${renderComments(comments,comment.id,depth+1)}
      </div>
    `).join("");
}

async function openPostComments(postId, focusCommentId=null){
  const post=[...followingPosts,...posts].find(item=>Number(item.id)===Number(postId));
  if(!post?._server){
    modal('<button class="modal-close" id="closeComments">×</button><h2>Conversation</h2><p class="sub">Comments on this sample post are a preview. Database comments are available on published posts.</p>');
    $("#closeComments").onclick=closeModal;
    return;
  }

  let comments=[];
  let replyTo=null;

  async function draw(){
    modal(`
      <button class="modal-close" id="closeComments">×</button>
      <h2>Conversation</h2>
      <p class="sub">Replies stay threaded beneath the comment they answer.</p>
      <div id="commentList">${renderComments(comments)||'<div class="empty">No comments yet. Start the conversation.</div>'}</div>
      <div class="comment" style="margin-top:16px">
        <div id="replyNotice" class="sub">${replyTo?"Replying to comment #"+replyTo:"Add a comment"}</div>
        <textarea id="newComment" maxlength="5000" placeholder="Write a thoughtful reply…" style="width:100%;min-height:90px"></textarea>
        <div style="display:flex;gap:8px;margin-top:8px">
          <button class="primary" id="sendComment">Publish</button>
          ${replyTo?'<button class="soft" id="cancelReply">Cancel reply</button>':""}
        </div>
      </div>
    `);
    $("#closeComments").onclick=closeModal;
    $("#cancelReply")?.addEventListener("click",()=>{replyTo=null;draw()});
    $$("[data-reply]").forEach(button=>button.onclick=()=>{replyTo=Number(button.dataset.reply);draw();$("#newComment")?.focus()});
    $("#sendComment").onclick=async()=>{
      if(!authUser){showAuthModal("login");return}
      const field=$("#newComment");
      const body=field.value.trim();
      if(!body) return;
      const button=$("#sendComment");
      button.disabled=true;
      button.textContent="Publishing…";
      try{
        const response=await fetch(`${API_BASE}/v1/posts/${postId}/comments`,{
          method:"POST",
          credentials:"include",
          headers:{"Content-Type":"application/json","Accept":"application/json"},
          body:JSON.stringify({body,parent_id:replyTo})
        });
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"Could not publish comment.");
        comments.push(data);
        replyTo=null;
        post.replies=(post.replies||0)+1;
        updatePostEverywhere(postId,{replies:post.replies});
        draw();
      }catch(error){
        alert(error.message);
        button.disabled=false;
        button.textContent="Publish";
      }
    };
  }

  try{
    const response=await fetch(`${API_BASE}/v1/posts/${postId}/comments`,{
      credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"
    });
    if(!response.ok) throw new Error("Could not load comments.");
    comments=await response.json();
    await draw();

    // Focus the exact comment or reply referenced by the notification.
    if(focusCommentId){
      requestAnimationFrame(()=>{
        const target=document.getElementById("comment"+focusCommentId);
        if(!target) return;

        target.scrollIntoView({behavior:"smooth",block:"center"});
        target.classList.add("notification-comment-target");

        window.setTimeout(()=>{
          target.classList.remove("notification-comment-target");
        },4000);
      });
    }
  }catch(error){
    modal(`<button class="modal-close" id="closeComments">×</button><h2>Conversation</h2><p class="sub">${esc(error.message)}</p>`);
    $("#closeComments").onclick=closeModal;
  }
}

function openMyProfileFromSidebar(){
  if(authUser?.username){
    openProfile(authUser.username);
  }else{
    showAuthModal("login");
  }
}

function wire(){

$("#notificationsButton") && ($("#notificationsButton").onclick=showNotifications);

$$(".left-bottom .profile").forEach(el=>{
  el.style.cursor="pointer";
  el.setAttribute("role","button");
  el.setAttribute("tabindex","0");
  el.addEventListener("click",openMyProfileFromSidebar);
  el.addEventListener("keydown",event=>{
    if(event.key==="Enter" || event.key===" "){
      event.preventDefault();
      openMyProfileFromSidebar();
    }
  });
});

$$("[data-profile]").forEach(b=>b.onclick=()=>openProfile(b.dataset.profile));

$("#channelVideosRefresh")?.addEventListener("click",()=>{
  channelVideosKey="";
  loadChannelVideos(true);
});

$("#channelVideoUpload")?.addEventListener("submit",async event=>{
  event.preventDefault();
  if(!authUser){showAuthModal("login");return;}
  const form=event.currentTarget;
  const button=$("#channelVideoSubmit");
  const message=$("#channelVideoMessage");

  const subtitleFile=form.querySelector('[name="subtitle_file"]')?.files?.[0]||null;
  const subtitleLanguage=form.querySelector('[name="subtitle_language_code"]')?.value.trim()||"";
  const subtitleLabel=form.querySelector('[name="subtitle_label"]')?.value.trim()||"";
  const subtitleDefault=Boolean(form.querySelector('[name="subtitle_is_default"]')?.checked);

  if(subtitleFile){
    if(!/^[a-zA-Z]{2,8}(?:-[a-zA-Z0-9]{1,8})*$/.test(subtitleLanguage)){
      message.textContent="Enter a valid subtitle language code, such as en or de-DE.";
      return;
    }
    if(!subtitleLabel||subtitleLabel.length>100){
      message.textContent="Enter a subtitle display name (maximum 100 characters).";
      return;
    }
    if(!/\.(vtt|srt)$/i.test(subtitleFile.name)){
      message.textContent="Subtitle files must use the .vtt or .srt format.";
      return;
    }
    if(subtitleFile.size===0||subtitleFile.size>2*1024*1024){
      message.textContent="Subtitle files must be between 1 byte and 2 MB.";
      return;
    }
  }

  button.disabled=true;
  message.textContent="Uploading video…";

  try{
    const videoPayload=new FormData(form);
    videoPayload.delete("subtitle_language_code");
    videoPayload.delete("subtitle_label");
    videoPayload.delete("subtitle_file");
    videoPayload.delete("subtitle_is_default");

    const response=await fetch(API_BASE + "/v1/videos",{
      method:"POST",
      credentials:"include",
      body:videoPayload
    });

    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Video upload failed.");

    const videoId=Number(data.video?.id);
    if(!Number.isSafeInteger(videoId)||videoId<=0){
      throw new Error("Video was accepted, but its ID could not be read. Check your video library.");
    }

    form.reset();

    message.textContent="Video uploaded. Attaching subtitles…";

    let subtitleMessage="";
    if(subtitleFile){
      const subtitlePayload=new FormData();
      subtitlePayload.append("language_code",subtitleLanguage);
      subtitlePayload.append("label",subtitleLabel);
      subtitlePayload.append("is_default",subtitleDefault?"true":"false");
      subtitlePayload.append("file",subtitleFile);

      try{
        const subtitleResponse=await fetch(
          API_BASE + "/v1/videos/"+videoId+"/subtitles",
          {
            method:"POST",
            credentials:"include",
            body:subtitlePayload
          }
        );
        const subtitleData=await subtitleResponse.json().catch(()=>({}));

        if(!subtitleResponse.ok){
          throw new Error(subtitleData.error||"Subtitle upload failed.");
        }

        subtitleMessage=" Subtitles attached successfully.";
      }catch(subtitleError){
        subtitleMessage=
          " Video uploaded successfully, but subtitles could not be attached: "+
          subtitleError.message+
          " You can add them later using the Subtitles button in your video library.";
      }
    }

    message.textContent=
      (data.message||"Video uploaded and queued for processing.")+
      subtitleMessage;

    channelVideosKey="";
    await loadChannelVideos(true);

  }catch(error){
    message.textContent=error.message;
  }finally{
    button.disabled=false;
  }
});


$("#watchVideosRefresh")?.addEventListener("click",loadDiscoveryVideos);
$("#exploreVideosRefresh")?.addEventListener("click",loadDiscoveryVideos);

$$("[data-channel-library-category]").forEach(button=>{
  button.addEventListener("click",()=>{
    channelLibraryCategory=button.dataset.channelLibraryCategory;
    render();
  });
});

$("#channelLibrarySort")?.addEventListener("change",event=>{
  channelLibrarySort=event.target.value;
  render();
});

$$("[data-video-play]").forEach(button=>{
  button.addEventListener("click",()=>playChannelVideo(button.dataset.videoPlay));
});

const startReplayPlayback=async(broadcastId,resume=true)=>{
  if(!Number.isSafeInteger(broadcastId)||broadcastId<=0) return;

  const segments=channelVideosData
    .filter(video=>
      Number(video.live_broadcast_id)===broadcastId &&
      video.status==="ready"
    )
    .slice()
    .sort((a,b)=>{
      const dateA=Date.parse(a.created_at||"")||0;
      const dateB=Date.parse(b.created_at||"")||0;
      return dateA-dateB||Number(a.id)-Number(b.id);
    });

  if(!segments.length) return;

  let saved=resume?readLiveReplayProgress(broadcastId):null;

  // Pull the account's latest position from the server.
  // Local progress remains available if the account request fails.
  if(resume&&Number(authUser?.id)){
    try{
      const response=await fetch(
        API_BASE + "/v1/videos/replays/"+broadcastId+"/progress",
        {credentials:"include",cache:"no-store"}
      );

      if(response.ok){
        const data=await response.json().catch(()=>({}));
        const remote=data.progress;
        const remoteVideoId=Number(remote?.video_id);
        const remoteTime=Number(remote?.current_time);
        const remoteUpdated=Number(remote?.updated_at)||0;

        const validRemote=Number.isSafeInteger(remoteVideoId)&&
          remoteVideoId>0&&Number.isFinite(remoteTime)&&
          remoteTime>=0&&remoteTime<=7200;

        if(validRemote&&(!saved||remoteUpdated>=Number(saved.updated_at||0))){
          saved={
            video_id:remoteVideoId,
            current_time:remoteTime,
            updated_at:remoteUpdated
          };

          const key=liveReplayProgressStorageKey(broadcastId);
          if(key){
            try{
              localStorage.setItem(key,JSON.stringify({
                broadcast_id:broadcastId,
                ...saved
              }));
            }catch(error){}
          }
        }else if(saved){
          // The device has a newer position; bring the cloud copy forward.
          syncLiveReplayProgressToServer(broadcastId,saved);
        }
      }
    }catch(error){
      // Continue with the local position when offline.
    }
  }

  let startIndex=0;
  let resumeState=null;

  if(saved){
    const foundIndex=segments.findIndex(
      segment=>Number(segment.id)===saved.video_id
    );

    if(foundIndex>=0){
      startIndex=foundIndex;
      const duration=Number(segments[foundIndex].duration_ms)||0;
      const maximum=duration>0
        ? Math.max(0,duration/1000-0.25)
        : 7200;

      resumeState={
        currentTime:Math.min(saved.current_time,maximum)
      };
    }else{
      clearLiveReplayProgress(broadcastId);
    }
  }

  playlistPlaybackQueue=[];
  playlistPlaybackIndex=-1;
  openVideoPlayer(segments[startIndex],false,segments,resumeState);
};

$$("[data-replay-play]").forEach(button=>{
  button.addEventListener("click",()=>{
    startReplayPlayback(Number(button.dataset.replayPlay),true);
  });
});

$$("[data-replay-start-over]").forEach(button=>{
  button.addEventListener("click",()=>{
    const broadcastId=Number(button.dataset.replayStartOver);
    clearLiveReplayProgress(broadcastId);
    startReplayPlayback(broadcastId,false);
  });
});

$$("[data-video-subtitles]").forEach(button=>{
  button.addEventListener("click",()=>{
    const id=Number(button.dataset.videoSubtitles);
    const video=channelVideosData.find(v=>Number(v.id)===id);
    openVideoSubtitleManager(id,video?.title||"Video");
  });
});

$$("[data-replay-details]").forEach(button=>{
  button.addEventListener("click",()=>{
    const broadcastId=Number(button.dataset.replayDetails);
    const replay=channelVideosData.find(
      video=>Number(video.live_broadcast_id)===broadcastId
    );

    if(!Number.isSafeInteger(broadcastId)||broadcastId<=0||!replay) return;

    const initialTitle=String(replay.title||"").replace(/^Replay\s*·\s*/,"");

    modal(`
      <button class="modal-close" id="replayDetailsClose" aria-label="Close">×</button>
      <h2>Edit livestream replay</h2>
      <p class="sub">These details apply to every recording segment and future segments of this livestream.</p>
      <form id="replayDetailsForm" class="music-form">
        <label>Livestream title
          <input class="search" name="title" maxlength="160"
            value="${esc(initialTitle)}" required>
        </label>
        <label>Description
          <textarea class="search" name="description" rows="5"
            maxlength="3000">${esc(replay.description||"")}</textarea>
        </label>
        <p class="sub" id="replayDetailsNotice" role="status"></p>
        <button class="primary" id="replayDetailsSubmit" type="submit">Save livestream details</button>
      </form>
    `);

    $("#replayDetailsClose")?.addEventListener("click",closeModal);

    $("#replayDetailsForm")?.addEventListener("submit",async event=>{
      event.preventDefault();

      const form=event.currentTarget;
      const submit=$("#replayDetailsSubmit");
      const notice=$("#replayDetailsNotice");
      const title=form.elements.title.value.trim();
      const description=form.elements.description.value.trim();

      if(!title||title.length>160||description.length>3000){
        notice.textContent="Check the title and description lengths.";
        return;
      }

      submit.disabled=true;
      notice.textContent="Saving livestream details…";

      try{
        const response=await fetch(
          API_BASE + "/v1/videos/replays/"+broadcastId+"/details",
          {
            method:"PUT",
            credentials:"include",
            headers:{"Content-Type":"application/json"},
            body:JSON.stringify({title,description})
          }
        );

        const data=await response.json().catch(()=>({}));
        if(!response.ok){
          throw new Error(data.error||"Could not update livestream details.");
        }

        channelVideosData.forEach(video=>{
          if(Number(video.live_broadcast_id)===broadcastId){
            video.title=data.title;
            video.description=data.description;
          }
        });

        channelVideosKey="";
        closeModal();
        await loadChannelVideos(true);
      }catch(error){
        notice.textContent=error.message;
        submit.disabled=false;
      }
    });
  });
});

$$("[data-replay-visibility]").forEach(select=>{
  select.addEventListener("change",async()=>{
    const broadcastId=Number(select.dataset.replayVisibility);
    const visibility=select.value;

    if(!Number.isSafeInteger(broadcastId)||broadcastId<=0||
       !["private","unlisted","public"].includes(visibility)){
      return;
    }

    select.disabled=true;
    try{
      const response=await fetch(
        API_BASE + "/v1/videos/replays/"+broadcastId+"/visibility",
        {
          method:"PUT",
          credentials:"include",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({visibility})
        }
      );
      const data=await response.json().catch(()=>({}));
      if(!response.ok){
        throw new Error(data.error||"Could not update replay visibility.");
      }

      channelVideosData.forEach(video=>{
        if(Number(video.live_broadcast_id)===broadcastId){
          video.visibility=visibility;
        }
      });
      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      const previous=new Set(
        channelVideosData
          .filter(video=>Number(video.live_broadcast_id)===broadcastId)
          .map(video=>video.visibility)
      );
      select.value=previous.size===1?[...previous][0]:"mixed";
      select.disabled=false;
      alert(error.message);
    }
  });
});

$$("[data-video-visibility]").forEach(select=>{
  select.addEventListener("change",async()=>{
    const id=Number(select.dataset.videoVisibility);
    const previous=channelVideosData.find(v=>Number(v.id)===id)?.visibility;
    const visibility=select.value;

    if(!Number.isSafeInteger(id)||!["private","unlisted","public"].includes(visibility)){
      if(previous) select.value=previous;
      return;
    }

    select.disabled=true;
    try{
      const response=await fetch(
        API_BASE + "/v1/videos/"+id+"/visibility",
        {
          method:"PUT",
          credentials:"include",
          headers:{"Content-Type":"application/json"},
          body:JSON.stringify({visibility})
        }
      );
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not update visibility.");

      const video=channelVideosData.find(v=>Number(v.id)===id);
      if(video) video.visibility=visibility;
      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      if(previous) select.value=previous;
      select.disabled=false;
      alert(error.message);
    }
  });
});


$$("[data-video-schedule]").forEach(form=>{
  form.addEventListener("submit",async event=>{
    event.preventDefault();
    const id=Number(form.dataset.videoSchedule);
    const input=form.querySelector('[name="scheduled_at"]');
    const visibility=form.querySelector('[name="visibility"]').value;
    const button=form.querySelector('button[type="submit"]');
    const scheduledDate=new Date(input.value);

    if(!Number.isSafeInteger(id)||id<=0||!input.value||!Number.isFinite(scheduledDate.getTime())){
      alert("Choose a valid publication date and time.");
      return;
    }
    if(scheduledDate.getTime()<=Date.now()+60000){
      alert("Choose a time at least one minute in the future.");
      return;
    }
    if(!["public","unlisted"].includes(visibility)) return;

    button.disabled=true;
    button.textContent="Scheduling…";
    try{
      const response=await fetch(API_BASE+"/v1/videos/"+id+"/schedule",{
        method:"POST",
        credentials:"include",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({scheduled_at:scheduledDate.toISOString(),visibility})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not schedule video.");
      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Schedule video";
    }
  });
});

$$("[data-video-cancel-schedule]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const id=Number(button.dataset.videoCancelSchedule);
    if(!Number.isSafeInteger(id)||id<=0||
       !confirm("Cancel this scheduled publication? The video will remain private.")) return;

    button.disabled=true;
    button.textContent="Cancelling…";
    try{
      const response=await fetch(API_BASE+"/v1/videos/"+id+"/schedule",{
        method:"DELETE",
        credentials:"include"
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not cancel video schedule.");
      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Cancel schedule";
    }
  });
});

$$("[data-replay-retry]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const id=Number(button.dataset.replayRetry);
    if(!Number.isSafeInteger(id)||id<=0) return;
    if(!confirm("Retry processing this livestream recording?")) return;

    button.disabled=true;
    button.textContent="Queueing…";

    try{
      const response=await fetch(
        API_BASE + "/v1/videos/"+id+"/retry-processing",
        {method:"POST",credentials:"include"}
      );
      const data=await response.json().catch(()=>({}));
      if(!response.ok){
        throw new Error(data.error||"Could not retry this replay.");
      }

      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Retry processing";
    }
  });
});

$$("[data-video-remove]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const id=Number(button.dataset.videoRemove);
    if(!Number.isSafeInteger(id)||!confirm("Remove this video from your channel?")) return;
    button.disabled=true;
    try{
      const response=await fetch(API_BASE + "/v1/videos/"+id,{
        method:"DELETE",credentials:"include"
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not remove video.");
      channelVideosKey="";
      await loadChannelVideos(true);
    }catch(error){
      alert(error.message);
      button.disabled=false;
    }
  });
});

$("#creatorAnalyticsDays")?.addEventListener("change",event=>{
  const days=Number(event.target.value);
  if(![7,30,90].includes(days)) return;
  creatorAnalyticsDays=days;
  render();
});
$("#creatorAnalyticsRefresh")?.addEventListener("click",()=>{
  loadCreatorAnalytics(true);
});
$("#creatorAnalyticsRetry")?.addEventListener("click",()=>{
  loadCreatorAnalytics(true);
});

$("#channelGamesRetry")?.addEventListener("click",()=>{
  loadChannelGames(true);
});

$("#channelGamesActivityRetry")?.addEventListener("click",()=>{
  loadChannelGamesActivity(true);
});

$("#channelGamesActivityPrivacy")?.addEventListener("click",async buttonEvent=>{
  const button=buttonEvent.currentTarget;
  const profile=creatorChannelData?.profile;
  if(!profile || !authUser) return;

  button.disabled=true;
  const nextPublic=!profile.games_activity_public;

  try{
    await gamesApi("/v1/profile/games-activity",{
      method:"PUT",
      headers:{"Content-Type":"application/json"},
      body:JSON.stringify({public:nextPublic})
    });

    profile.games_activity_public=nextPublic;
    channelGamesActivityKey="";
    await loadChannelGamesActivity(true);
    render();
  }catch(error){
    alert(error.message);
    button.disabled=false;
  }
});

$$("[data-channel-game-open]").forEach(b=>{
  b.onclick=()=>{
    const gameId=Number(b.dataset.channelGameOpen);
    gamesSection="store";
    gamesSelectedId=0;
    gamesSelected=null;
    go("Games");
    openGameDetails(gameId);
  };
});

$$("[data-channel-tab]").forEach(b=>{
  b.onclick=()=>{creatorChannelSection=b.dataset.channelTab;render()};
});

$("#cosmeticsRetry")?.addEventListener("click",()=>loadProfileCosmetics(true));

$$("[data-profile-style-field]").forEach(input => {
  input.addEventListener("input", updateProfileStylePreview);
  input.addEventListener("change", updateProfileStylePreview);
});
updateProfileStylePreview();

$("#profileStyleSave")?.addEventListener("click", async event => {
  const button = event.currentTarget;
  const status = $("#profileStyleStatus");
  button.disabled = true;
  button.textContent = "Saving…";
  if (status) status.textContent = "";

  try {
    const saved = await gamesApi("/v1/profile/style", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(getProfileStyleFromCustomizer())
    });
    profileStyleData = { ...DEFAULT_PROFILE_STYLE, ...saved };
    profileStyleLoadedKey = authUser?.username?.toLowerCase() || "";
    profileStyleError = "";
    await refreshCosmeticViews();
  } catch (error) {
    if (status) status.textContent = error.message || "Could not save appearance.";
    button.disabled = false;
    button.textContent = "Save appearance";
  }
});

$("#profileStyleReset")?.addEventListener("click", async event => {
  const button = event.currentTarget;
  const status = $("#profileStyleStatus");
  button.disabled = true;
  button.textContent = "Resetting…";
  if (status) status.textContent = "";

  try {
    await gamesApi("/v1/profile/style/reset", { method: "POST" });
    profileStyleData = { ...DEFAULT_PROFILE_STYLE };
    profileStyleLoadedKey = authUser?.username?.toLowerCase() || "";
    profileStyleError = "";
    await refreshCosmeticViews();
  } catch (error) {
    if (status) status.textContent = error.message || "Could not reset appearance.";
    button.disabled = false;
    button.textContent = "Reset to defaults";
  }
});

$("#claimGamerStarter")?.addEventListener("click",async buttonEvent=>{
  const button=buttonEvent.currentTarget;
  button.disabled=true;
  button.textContent="Claiming…";
  try{
    await gamesApi("/v1/profile/cosmetics/claim-starter",{method:"POST"});
    await loadProfileCosmetics(true);
  }catch(error){
    alert(error.message);
    button.disabled=false;
    button.textContent="Claim free cosmetic";
  }
});


$("#claimAvatarDecorations")?.addEventListener("click", async event => {
  const button = event.currentTarget;
  button.disabled = true;
  button.textContent = "Claiming…";
  try {
    await gamesApi("/v1/profile/cosmetics/claim-avatar-decorations", {
      method: "POST"
    });
    await loadProfileCosmetics(true);
  } catch (error) {
    alert(error.message || "Could not claim avatar decorations.");
    button.disabled = false;
    button.textContent = "Claim collection";
  }
});

$$("[data-cosmetic-equip]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const card=button.closest(".cosmetic-inventory-card");
    const slot=card?.querySelector("[data-cosmetic-slot]")?.value;
    const cosmeticKey=button.dataset.cosmeticEquip;
    if(!slot||!cosmeticKey) return;

    button.disabled=true;
    button.textContent="Equipping…";
    try{
      await gamesApi("/v1/profile/cosmetics/equipment",{
        method:"PUT",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({slot,cosmetic_key:cosmeticKey})
      });
      await refreshCosmeticViews();
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Equip";
    }
  });
});

$$("[data-cosmetic-unequip]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const slot=button.dataset.cosmeticUnequip;
    if(!slot) return;

    button.disabled=true;
    try{
      await gamesApi("/v1/profile/cosmetics/equipment",{
        method:"PUT",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({slot,cosmetic_key:null})
      });
      await refreshCosmeticViews();
    }catch(error){
      alert(error.message);
      button.disabled=false;
    }
  });
});
$("#channelEditProfile")?.addEventListener("click",()=>{
  showEditProfile(creatorChannelData.profile);
});
$("#channelSignIn")?.addEventListener("click",()=>showAuthModal("login"));
$("#channelFollow")?.addEventListener("click",async()=>{
  const button=$("#channelFollow");
  const p=creatorChannelData?.profile;
  if(!p) return;
  button.disabled=true;
  try{
    const response=await fetch(
      API_BASE + "/v1/profiles/"+
      encodeURIComponent(p.username)+"/follow",
      {
        method:p.is_following?"DELETE":"POST",
        credentials:"include"
      }
    );
    const result=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(result.error||"Follow update failed.");
    await loadFollowingFeed();
    await openProfile(p.username);
  }catch(error){
    alert(error.message);
    button.disabled=false;
  }
});

$("#followingSignIn")?.addEventListener("click",()=>showAuthModal("login"));
$("#retryFollowing")?.addEventListener("click",loadFollowingFeed);

$$("[data-feed]").forEach(b=>b.onclick=()=>{feed=b.dataset.feed;render();if(feed==="Following")loadFollowingFeed()});
$("#publish")?.addEventListener("click", async () => {
    const t=$("#composeText").value.trim();
    if(!t) return;
    if(!authUser){showAuthModal("login");return;}

    const button=$("#publish");
    button.disabled=true;
    button.textContent="Posting…";

    try{
      const response=await fetch(API_BASE + "/v1/posts",{
        method:"POST",
        credentials:"include",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({text:t,tags:""})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok){
        if(response.status===401){
          authUser=null;
          updateSidebarProfile();
        }
        throw new Error(data.error||"HTTP "+response.status);
      }
      posts.unshift(data);
      persist();
      if(feed==="Following") await loadFollowingFeed();
      else render();
    }catch(error){
      alert("Could not publish: "+error.message);
      button.disabled=false;
      button.textContent="Post";
    }
});
$$("[data-like]").forEach(b=>b.onclick=async()=>{
  const id=Number(b.dataset.like);
  const post=[...followingPosts,...posts].find(item=>Number(item.id)===id);
  if(!post?._server){alert("Likes are enabled on published posts.");return}
  if(!authUser){showAuthModal("login");return}
  const wasLiked=serverLikedIds.has(id);
  b.disabled=true;
  try{
    const response=await fetch(`${API_BASE}/v1/posts/${id}/like`,{
      method:wasLiked?"DELETE":"POST",credentials:"include",
      headers:{"Accept":"application/json"}
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not update like.");
    if(data.liked) serverLikedIds.add(id); else serverLikedIds.delete(id);
    updatePostEverywhere(id,{likes:data.likes});
    render();
  }catch(error){alert(error.message);b.disabled=false}
});
$$("[data-save]").forEach(b=>b.onclick=async()=>{
  const id=Number(b.dataset.save);
  const post=[...followingPosts,...posts].find(item=>Number(item.id)===id);
  if(!post?._server){
    saved=saved.includes(id)?saved.filter(x=>x!==id):[...saved,id];
    persist();render();return;
  }
  if(!authUser){showAuthModal("login");return}
  const wasSaved=serverSavedIds.has(id);
  b.disabled=true;
  try{
    const response=await fetch(`${API_BASE}/v1/posts/${id}/save`,{
      method:wasSaved?"DELETE":"POST",credentials:"include",
      headers:{"Accept":"application/json"}
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not update saved post.");
    if(data.saved){
      serverSavedIds.add(id);
      if(!serverSavedPosts.some(item=>Number(item.id)===id))
        serverSavedPosts.unshift({...post});
    }else{
      serverSavedIds.delete(id);
      serverSavedPosts=serverSavedPosts.filter(item=>Number(item.id)!==id);
    }
    render();
  }catch(error){alert(error.message);b.disabled=false}
});
$$("[data-quote]").forEach(b=>b.onclick=()=>{
  const id=Number(b.dataset.quote);
  const post=[...followingPosts,...posts,...serverSavedPosts].find(item=>Number(item.id)===id);
  if(!post?._server){alert("Quote posts are available on published posts.");return}
  if(!authUser){showAuthModal("login");return}
  modal(`<button class="modal-close" id="closeQuote">×</button>
    <h2>Quote post</h2>
    <div class="quoted-post">
      <div class="quoted-author">${esc(post.name)} · ${esc(post.handle||"")}</div>
      <div class="quoted-text">${esc(post.text)}</div>
    </div>
    <textarea id="quoteText" class="search" style="width:100%;min-height:110px;margin-top:14px" placeholder="Add your thoughts…"></textarea>
    <button class="primary" id="publishQuote" style="margin-top:12px">Publish quote</button>`);
  $("#closeQuote").onclick=closeModal;
  $("#publishQuote").onclick=async()=>{
    const text=$("#quoteText").value.trim();
    if(!text){alert("Add your thoughts before publishing.");return}
    const button=$("#publishQuote");
    button.disabled=true;
    button.textContent="Publishing…";
    try{
      const response=await fetch(API_BASE + "/v1/posts",{
        method:"POST",
        credentials:"include",
        headers:{"Content-Type":"application/json","Accept":"application/json"},
        body:JSON.stringify({text,tags:"",quoted_post_id:id})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"Could not publish quote.");
      posts.unshift({...data,_server:true});
      closeModal();
      if(tab==="Home"&&feed==="Following") await loadFollowingFeed();
      else render();
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Publish quote";
    }
  };
});
$$("[data-repost]").forEach(b=>b.onclick=async()=>{
  const id=Number(b.dataset.repost);
  const post=[...followingPosts,...posts,...serverSavedPosts].find(item=>Number(item.id)===id);
  if(!post?._server){alert("Reposting is available on published posts.");return}
  if(!authUser){showAuthModal("login");return}
  const wasReposted=serverRepostedIds.has(id);
  b.disabled=true;
  try{
    const response=await fetch(`${API_BASE}/v1/posts/${id}/repost`,{
      method:wasReposted?"DELETE":"POST",
      credentials:"include",
      headers:{"Accept":"application/json"}
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not update repost.");
    if(data.reposted) serverRepostedIds.add(id);
    else serverRepostedIds.delete(id);
    updatePostEverywhere(id,{reposts:data.reposts});
    render();
  }catch(error){
    alert(error.message);
    b.disabled=false;
  }
});
$$("[data-edit]").forEach(b=>b.onclick=()=>{
  const id=Number(b.dataset.edit);
  const p=[...followingPosts,...posts,...serverSavedPosts].find(x=>Number(x.id)===id);
  if(!p){alert("Could not find this post.");return}
  if(p._server&&!authUser){showAuthModal("login");return}
  modal(`<button class="modal-close" id="close">×</button><h2>Edit post</h2><textarea id="editText" class="search" style="width:100%;min-height:130px">${esc(p.text)}</textarea><button class="primary" id="saveEdit">Save changes</button>`);
  $("#close").onclick=closeModal;
  $("#saveEdit").onclick=async()=>{
    const text=$("#editText").value.trim();
    if(!text){alert("Post text cannot be empty.");return}
    const button=$("#saveEdit");
    button.disabled=true;
    button.textContent="Saving…";
    try{
      if(p._server){
        const response=await fetch(`${API_BASE}/v1/posts/${id}`,{
          method:"PUT",
          credentials:"include",
          headers:{"Content-Type":"application/json","Accept":"application/json"},
          body:JSON.stringify({text,tags:p.tags||""})
        });
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"Could not save post changes.");
        updatePostEverywhere(id,{...data,_server:true});
      }else{
        updatePostEverywhere(id,{text,edited:true});
        persist();
      }
      closeModal();
      render();
    }catch(error){
      alert(error.message);
      button.disabled=false;
      button.textContent="Save changes";
    }
  };
});

$$("[data-share]").forEach(b=>b.onclick=async()=>{
  const id=Number(b.dataset.share);
  const post=[...followingPosts,...posts,...serverSavedPosts].find(x=>Number(x.id)===id);
  const shareUrl=new URL(window.location.href);
  shareUrl.hash="post"+id;
  const shareData={
    title:"Katz-box post",
    text:post?.text||"Take a look at this post on Katz-box.",
    url:shareUrl.toString()
  };
  try{
    if(navigator.share){
      await navigator.share(shareData);
    }else if(navigator.clipboard?.writeText){
      await navigator.clipboard.writeText(shareData.url);
      alert("Post link copied to clipboard.");
    }else{
      prompt("Copy this post link:",shareData.url);
    }
  }catch(error){
    if(error.name==="AbortError") return;
    try{
      if(navigator.clipboard?.writeText){
        await navigator.clipboard.writeText(shareData.url);
        alert("Post link copied to clipboard.");
      }else{
        prompt("Copy this post link:",shareData.url);
      }
    }catch(_copyError){
      prompt("Copy this post link:",shareData.url);
    }
  }
});

$$("[data-comment]").forEach(b=>b.onclick=()=>openPostComments(Number(b.dataset.comment)));
$("#close")?.addEventListener("click",closeModal);
$$("[data-vote]").forEach(b=>b.onclick=()=>{let s=b.querySelector("span");s.textContent=+s.textContent+1});
$$("[data-collapse]").forEach(b=>b.onclick=()=>{let x=$("#child1");x.hidden=!x.hidden;b.textContent=x.hidden?"Expand":"Collapse"});
$$("[data-note]").forEach(b=>b.onclick=()=>{let p=posts.find(x=>x.id==b.dataset.note);p.helpful=(p.helpful||12)+1;persist();render()});
$$("[data-story]").forEach(b=>b.onclick=()=>modal(`<button class="modal-close" id="close">×</button><div class="empty" style="font-size:50px">◉</div><h2>${b.dataset.story}'s story</h2><p class="sub">A little moment from today. Stories expire after 24 hours.</p>`));
$("#close")?.addEventListener("click",closeModal);
$("#newFeed")?.addEventListener("click",()=>modal(`<button class="modal-close" id="close">×</button><h2>Create a custom feed</h2><input class="search" id="feedName" placeholder="Feed name (e.g. Open source)" style="width:100%"><p class="sub">Choose topics and people. This feed is yours; no engagement ranking.</p><button class="primary" id="makeFeed">Create feed</button>`));
$("#makeFeed")?.addEventListener("click",()=>{let n=$("#feedName").value.trim();if(n){feed=n;closeModal();render()}});
$("#discoveryToggle")?.addEventListener("click",()=>{settings.discovery=!settings.discovery;render()});
$("#aiToggle")?.addEventListener("click",()=>{settings.ai=!settings.ai;render()});
$("#newBoard")?.addEventListener("click",()=>modal(`<button class="modal-close" id="close">×</button><h2>Create a board</h2><input class="search" id="boardName" placeholder="Board name" style="width:100%"><button class="primary" id="makeBoard" style="margin-top:12px">Create</button>`));
$("#makeBoard")?.addEventListener("click",()=>{let n=$("#boardName").value.trim();if(n){let el=document.createElement("div");el.className="board";el.innerHTML=`<div class="board-art">✦</div><div><b>${esc(n)}</b><small>0 saves</small></div>`;$("#boardGrid").append(el);closeModal()}});
$("#boardSearch")?.addEventListener("input",e=>$$(".board").forEach(x=>x.hidden=!x.textContent.toLowerCase().includes(e.target.value.toLowerCase())));
$$("[data-join]").forEach(b=>b.onclick=()=>{modal(`<button class="modal-close" id="close">×</button><h2>${b.dataset.join}</h2><p class="sub">Community space · public channels</p><p> #general　　#guides　　#show-and-tell</p><button class="primary" id="joinVoice">Drop into voice</button>`);$("#close").onclick=closeModal;$("#joinVoice").onclick=()=>{closeModal();alert("Joined voice room (prototype state).")}});
$("#joinVoice")?.addEventListener("click",()=>alert("Joined voice room (prototype state)."));
$("#videoShape")?.addEventListener("click",()=>{let p=$(".video-player");p.style.aspectRatio=p.style.aspectRatio==="9/16"?"16/9":"9/16";p.style.maxWidth=p.style.aspectRatio==="9/16"?"300px":"100%"});
$$("[data-seek]").forEach(b=>b.onclick=()=>{let p=$(".video-player");p.firstChild.textContent="▶  Jumped to "+b.dataset.seek+"s"});
$$("[data-chat]").forEach(b=>b.onclick=()=>{activeChat=b.dataset.chat;messages=[];render()});
$("#sendMessage")?.addEventListener("click",()=>{let v=$("#messageInput").value.trim();if(v){messages.push(v);render()}});
$("#messageInput")?.addEventListener("keydown",e=>{if(e.key==="Enter")$("#sendMessage").click()});
}
$("#nav").addEventListener("click",e=>{let b=e.target.closest("[data-tab]");if(b)go(b.dataset.tab)});
$("#mobileNav").addEventListener("click",e=>{let b=e.target.closest("[data-tab]");if(b)go(b.dataset.tab)});
$("#theme").onclick=()=>document.body.classList.toggle("light");
function showSettings(){
  const preferenceRows = [
    ["stories","Stories bar","Hide ephemeral stories"],
    ["notes","Community notes","Show reader-added context"],
    ["video","Video hub","Show long-form video"],
    ["shorts","Short-form video","Keep short-form video out of your experience"],
    ["ai","AI-generated content","Show AI-labeled content"],
    ["discovery","Algorithmic discovery","Opt in to interest-based recommendations"],
    ["strict","Strict privacy relay","Route supported requests through a privacy relay (demo toggle)"]
  ];

  modal(`<button class="modal-close" id="close">×</button>
    <h2>Your Katz-box</h2>
    <p class="sub">Choose the internet you want to see.</p>
    ${preferenceRows.map(x=>`
      <label class="setting">
        <span><b>${x[1]}</b><small>${x[2]}</small></span>
        <input class="switch" type="checkbox" data-setting="${x[0]}" ${settings[x[0]]?"checked":""}>
      </label>
    `).join("")}
    <p class="sub">Privacy controls shown here are prototype preferences only; they do not configure network routing.</p>
    <div class="settings-account-actions">
      ${authUser ? `
        <p class="sub">Signed in as @${esc(authUser.username)}</p>
        <button class="soft" id="settingsAuthenticator" type="button">Two-factor authentication (2FA)</button>
        <button class="soft" id="settingsSignOut" type="button">Log out</button>
      ` : `
        <button class="primary" id="settingsSignIn" type="button">Sign in</button>
      `}
    </div>`);

  $("#close").onclick=closeModal;
  $("#settingsAuthenticator")?.addEventListener("click",()=>showAuthenticatorSettings());
  $("#settingsSignOut")?.addEventListener("click",signOutAccount);
  $("#settingsSignIn")?.addEventListener("click",()=>showAuthModal("login"));
}

$("#settingsOpen").onclick=showSettings;
$("#modalContent").addEventListener("change",e=>{if(e.target.dataset.setting)settings[e.target.dataset.setting]=e.target.checked});
$("#modal").addEventListener("click",e=>{if(e.target.id==="modal")closeModal()});
$("#disconnect").onclick=()=>alert("Disconnected from voice room (prototype).");
$$("[data-toggle]").forEach(b=>b.onclick=()=>{b.classList.toggle("active");b.style.color=b.classList.contains("active")?"var(--accent)":""});
render();
handleAuthLink();
restoreAuthSession();

// Load the authenticated, chronological Following feed.
async function loadFollowingFeed() {
    const requestId = ++followingFeedRequestId;

    if (!authUser) {
        followingPosts = [];
        followingFeedLoading = false;
        followingFeedError = "";
        if (tab === "Home" && feed === "Following") render();
        return;
    }

    followingFeedLoading = true;
    followingFeedError = "";
    if (tab === "Home" && feed === "Following") render();

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), 15000);

    try {
        const response = await fetch(API_BASE + "/v1/feed/following", {
            method: "GET",
            credentials: "include",
            headers: { "Accept": "application/json" },
            cache: "no-store",
            signal: controller.signal
        });

        const data = await response.json().catch(() => ({}));

        if (requestId !== followingFeedRequestId) return;

        if (!response.ok) {
            if (response.status === 401) {
                authUser = null;
                updateSidebarProfile();
                throw new Error("Your session expired. Please sign in again.");
            }
            throw new Error(data.error || "Could not load your Following feed.");
        }

        if (!Array.isArray(data)) {
            throw new Error("The Following feed returned an invalid response.");
        }

        followingPosts = data.map(post => ({...post, _server:true}));
    } catch (error) {
        if (requestId !== followingFeedRequestId) return;

        followingFeedError = error.name === "AbortError"
            ? "The Following feed took too long to respond. Please retry."
            : error.message || "Could not load your Following feed.";
        followingPosts = [];
    } finally {
        clearTimeout(timeoutId);

        if (requestId === followingFeedRequestId) {
            followingFeedLoading = false;
            if (tab === "Home" && feed === "Following") render();
        }
    }
}

// Load posts from the Rust API.
async function loadApiPosts() {
    try {
        const response = await fetch(API_BASE + "/v1/posts", {
            headers: { "Accept": "application/json" },
            cache: "no-store"
        });

        if (!response.ok) throw new Error("HTTP " + response.status);

        const apiPosts = (await response.json()).map(post => ({...post, _server:true}));
        const apiIds = new Set(apiPosts.map(post => String(post.id)));

        posts = [
            ...apiPosts,
            ...posts.filter(post => !apiIds.has(String(post.id)))
        ];

        persist();
        if (tab === "Home") render();
    } catch (error) {
        console.warn("Could not load API posts:", error);
    }
}

loadApiPosts();

// KATZBOX API CONNECTION STATUS
async function refreshApiStatus() {
    const indicator = document.getElementById("apiStatus");
    if (!indicator) return;

    try {
        const response = await fetch(API_BASE + "/health", {
            method: "GET",
            headers: { "Accept": "application/json" },
            cache: "no-store"
        });

        if (!response.ok) {
            throw new Error("HTTP " + response.status);
        }

        const data = await response.json();

        if (data.status !== "ok") {
            throw new Error("Unexpected API status");
        }

        indicator.textContent = "● API connected";
        indicator.dataset.state = "connected";
        indicator.title = "Katz-box API is responding";
    } catch (error) {
        indicator.textContent = "● API offline";
        indicator.dataset.state = "offline";
        indicator.title = "Cannot reach Katz-box API: " + error.message;
    }
}

refreshApiStatus();
window.setInterval(refreshApiStatus, 10000);
window.setTimeout(mediaDockRestoreLast, 250);
