const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
let authUser = null;
let creatorChannelData = null;
let creatorChannelSection = "Posts";
let channelVideosData = [];
let channelLibraryCategory = "all";
let channelLibrarySort = "newest";
let channelVideosKey = "";
let channelVideosLoading = false;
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
let serverLikedIds=new Set(), serverSavedIds=new Set(), serverRepostedIds=new Set(), serverSavedPosts=[];
let saved=JSON.parse(localStorage.getItem("kb_saved")||"[]"), messages=["Hey! Did you get a chance to look at the new mockups?","I did — the spacing feels much calmer now. Nice work.","Thank you! I'll push the update tonight."], tab="Home",feed="Following",activeChat="Mira Chen",commentSort="Top",votes={},collapsed={},settings={video:true,ai:true,discovery:false,stories:true,notes:true,shorts:false,strict:false};
const persist=()=>{localStorage.setItem("kb_posts",JSON.stringify(posts));localStorage.setItem("kb_saved",JSON.stringify(saved))};
let playlistLibrary = [];
let activePlaylistData = null;
let activePlaylistId = null;
let playlistPlaybackQueue = [];
let playlistPlaybackIndex = -1;


function go(t){tab=t;$$(".nav,.mobile-nav button").forEach(b=>b.classList.toggle("active",b.dataset.tab===t));render()}
function header(title,sub,action=""){return `<div class="page-head"><div><h1>${title}</h1><div class="sub">${sub}</div></div>${action}</div>`}
function postCard(p){return `<article class="post" id="post${p.id}">${p.reposted_by?`<div class="repost-attribution">↻ ${esc(p.reposted_by_display_name||p.reposted_by)} reposted</div>`:""}<div class="post-head"><div class="avatar">${p.avatar_url?`<img src="${esc(p.avatar_url)}" alt="" loading="lazy">`:esc(p.avatar||"K")}</div><div><button class="post-author profile-link" data-profile="${esc(String(p.handle||"").replace(/^@/,""))}">${esc(p.name)}</button><div class="handle">${p.handle} · ${p.time}${p.edited?" · edited":""}</div></div><span class="time">•••</span></div><div class="post-body">${esc(p.text)} <span class="tag">${p.tags||""}</span></div>${p.quoted_post_id?`<div class="quoted-post"><div class="quoted-author">${esc(p.quoted_name||"Original author")} · ${esc(p.quoted_handle||"")}</div><div class="quoted-text">${esc(p.quoted_text||"Original post unavailable")}</div></div>`:""}${p.media?`<div class="post-media">${p.media}</div>`:""}${p.note&&settings.notes?`<div class="note"><b>✳ Community context</b>Readers added context they thought people might want to know.<br>${p.note}<button data-note="${p.id}">Helpful? <span>${p.helpful||12}</span></button></div>`:""}<div class="post-actions"><button data-comment="${p.id}">◯ ${p.replies} replies</button><button data-like="${p.id}" class="${p._server&&serverLikedIds.has(Number(p.id))?"active":""}">${p._server&&serverLikedIds.has(Number(p.id))?"♥":"♡"} ${p.likes||0}</button><button data-save="${p.id}">${(p._server?serverSavedIds.has(Number(p.id)):saved.includes(p.id))?"▣ Saved":"▧ Save"}</button><button data-quote="${p.id}">❞ Quote</button><button data-repost="${p.id}" class="${p._server&&serverRepostedIds.has(Number(p.id))?"active":""}">${p._server&&serverRepostedIds.has(Number(p.id))?"↻ Undo repost":"↻ Repost"}${p._server&&p.reposts?` ${p.reposts}`:""}</button><button data-edit="${p.id}">✎ Edit</button><button data-share="${p.id}">↗ Share</button></div></article>`}
function esc(s){return String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]))}
function home(){
  let list=feed==="Pulse"?[...posts].reverse():posts;
  let feedContent;

  if(feed==="Following"){
    if(!authUser){
      feedContent='<div class="empty">Sign in to see posts from people you follow.<br><button class="primary" id="followingSignIn" style="margin-top:12px">Sign in</button></div>';
    }else if(followingFeedLoading){
      feedContent='<div class="empty">Loading your Following feed…</div>';
    }else if(followingFeedError){
      feedContent=`<div class="empty">${esc(followingFeedError)}<br><button class="soft" id="retryFollowing" style="margin-top:12px">Try again</button></div>`;
    }else if(followingPosts.length){
      feedContent=followingPosts.map(postCard).join("");
    }else{
      feedContent='<div class="empty">Your Following feed is quiet.<br>Visit Explore, find people whose posts you enjoy, and follow them. Your posts will appear here too.</div>';
    }
  }else{
    feedContent=list.map(postCard).join("");
  }

  return `${header("A little less noise.","Your people. Your pace. Your feed.",'<button class="soft" id="newFeed">＋ Custom feed</button>')}<div class="tabs">${["Following","Pulse","Tech","Design","Gaming"].map(x=>`<button class="tab ${feed===x?"active":""}" data-feed="${x}">${x==="Pulse"?"◉ ":""}${x}</button>`).join("")}</div>${settings.stories?`<div class="stories">${["Your story","Mira","Theo","Nadia","Studio N.","Pixel"].map((x,i)=>`<button class="story" data-story="${x}"><div class="story-ring"><div>${["＋","M","T","N","S","P"][i]}</div></div>${x}</button>`).join("")}</div>`:""}<div class="composer"><div class="compose-row"><div class="avatar me">${authUser?.avatar_url?`<img src="${esc(authUser.avatar_url)}" alt="" loading="lazy">`:"K"}</div><textarea id="composeText" placeholder="Share something worth sharing…"></textarea></div><div class="compose-bottom"><span>◉ Thoughtful by default</span><button class="primary" id="publish">Post</button></div></div><div id="feedPosts">${feedContent}</div>`;
}


async function playlistApi(path, options={}) {
  const headers = {
    "Accept": "application/json",
    ...(options.headers || {})
  };

  if (options.body && !(options.body instanceof FormData)) {
    headers["Content-Type"] = "application/json";
  }

  const response = await fetch("http://127.0.0.1:3000" + path, {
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

let playerCinemaMode = false;

function syncPlayerCinemaMode(buttonId) {
  const root = $("#modal");
  root?.classList.toggle("cinema-mode", playerCinemaMode);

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

function openPlaylistAudioPlayer(item) {
  disposeActiveVideoHls();
  disposePlayerSubtitles();
  const trackId = Number(item.content_id);
  const streamUrl = "http://127.0.0.1:3000/v1/music/tracks/" + trackId + "/stream";
  const position = playlistPlaybackIndex + 1;
  const total = playlistPlaybackQueue.length;

  modal(`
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
      <audio id="playlistAudioElement" controls ${videoAutoplayEnabled ? "autoplay" : ""}
        preload="metadata" crossorigin="use-credentials" src="${streamUrl}"></audio>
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

  audio?.addEventListener("ended", () => {
    if (videoAutoplayEnabled &&
        playlistPlaybackIndex < playlistPlaybackQueue.length - 1) {
      playPlaylistVideoAt(playlistPlaybackIndex + 1);
    } else if ($("#playlistAudioNotice")) {
      $("#playlistAudioNotice").textContent =
        playlistPlaybackIndex >= playlistPlaybackQueue.length - 1
          ? "Playlist finished. You can replay an item or go back."
          : "Track finished. Autoplay is off; use Next to continue.";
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
    closeModal();
  };

  if (videoAutoplayEnabled) {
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
    const response=await fetch("http://127.0.0.1:3000/v1/videos/shorts",{credentials:"include"});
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
          poster="http://127.0.0.1:3000/v1/videos/${Number(v.id)}/poster"
          src="http://127.0.0.1:3000/v1/videos/${Number(v.id)}/stream"></video>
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
    const base="http://127.0.0.1:3000/v1/videos/"+id;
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

function disposeActiveVideoHls() {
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
    "http://127.0.0.1:3000/v1/videos/" + videoId + "/hls/master.m3u8";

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
    "http://127.0.0.1:3000/v1/videos/" + videoId + "/hls/master.m3u8";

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

    let recoveryAttempted = false;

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

      if (responseCode === 404 || responseCode >= 500) {
        useMp4Fallback("Adaptive stream unavailable. Using standard MP4.");
        return;
      }

      if (
        data.type === HlsClass.ErrorTypes.NETWORK_ERROR &&
        !recoveryAttempted
      ) {
        recoveryAttempted = true;
        hls.startLoad();
        return;
      }

      if (
        data.type === HlsClass.ErrorTypes.MEDIA_ERROR &&
        !recoveryAttempted
      ) {
        recoveryAttempted = true;
        hls.recoverMediaError();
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
      "http://127.0.0.1:3000/v1/videos/" +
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
          "http://127.0.0.1:3000/v1/profiles/" +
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

function openVideoPlayer(video, short=false){
  disposePlayerAudioProcessing();
  disposeActiveVideoHls();
  disposePlayerSubtitles();
  const id=Number(video.id);
  const streamUrl="http://127.0.0.1:3000/v1/videos/"+id+"/stream";
  const posterUrl="http://127.0.0.1:3000/v1/videos/"+id+"/poster";
  activeSocialVideo=video;

  modal(`<button class="modal-close" id="videoPlayerClose">×</button>
    <div class="channel-video-player ${short?"channel-video-player-short":""}">
      <video id="katzVideoPlayer" controls ${videoAutoplayEnabled?"autoplay":""}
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
    ${playlistQueuePanel()}
    <div class="video-watch-heading">
      <div class="video-watch-title-row">
        <h2>${esc(video.title)}</h2>
        <span class="sub" id="playerViewCount">
          ${Number(video.view_count)||0} views
        </span>
      </div>
      <p class="sub video-watch-description">${esc(video.description||"")}</p>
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
          "http://127.0.0.1:3000/v1/videos/"+id+"/view",
          {
            method:"POST",
            credentials:"include",
            headers:{"X-Katzbox-Viewer":katzViewerKey()}
          }
        );
        const data=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(data.error||"View could not be recorded.");
        if(Number.isFinite(Number(data.view_count))){
          video.view_count=Number(data.view_count);
          const counter=$("#playerViewCount");
          if(counter) counter.textContent=video.view_count+" views";
        }
      }catch(error){
        viewSent=false;
        if(notice) notice.textContent=error.message;
      }
    },1000);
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

  player?.addEventListener("ended", () => {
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
    $("#modal")?.classList.remove("video-dimmed");
    resetPlayerCinemaMode();
    closeModal();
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
        "http://127.0.0.1:3000/v1/videos/"+id+"/report",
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
    $("#modal")?.classList.toggle("video-dimmed",e.target.checked);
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
      title:video.title||"Katz-box video",
      text:video.description||"",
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
      link.download=(String(video.title||"katz-video")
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
      <img class="discovery-video-poster" src="http://127.0.0.1:3000/v1/videos/${id}/poster" alt="" loading="lazy">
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
    const response=await fetch("http://127.0.0.1:3000/v1/videos",{credentials:"include"});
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
  return `${header("Watch something good.","Real videos from Katz-box creators.")}<div class="page-head"><h2>Creator videos</h2><button class="soft" id="watchVideosRefresh">↻ Refresh</button></div><div id="watchVideoGrid" class="discovery-video-grid"><div class="empty">Loading creator videos…</div></div><div class="note">Looking for quick vertical videos? Visit Shorts for the swipeable feed.</div>`;
}

function explore(){
  return `${header("Find your people.","Discover creators, videos and communities.",'<button class="soft" id="discoveryToggle">${settings.discovery?"Discovery on":"Hide algorithmic discovery"}</button>')}<div class="tabs"><button class="tab active">For your interests</button><button class="tab" id="aiToggle">${settings.ai?"AI content visible":"AI content hidden"}</button><button class="tab">Latest</button></div>${settings.discovery?`<div class="note">Opt-in discovery is enabled. Suggestions are based on selected interests, not engagement bait.</div>`:`<div class="note">Discovery is paused. You're seeing followed topics and community-curated picks only.</div>`}<div class="page-head"><h2>Creator videos</h2><button class="soft" id="exploreVideosRefresh">↻ Refresh</button></div><div id="exploreVideoGrid" class="discovery-video-grid"><div class="empty">Loading creator videos…</div></div><div class="page-head"><h2>Explore topics</h2></div><div class="grid">${[["🌿","Slow living","Thoughtful routines & spaces","2.4k members"],["🦀","Rust & systems","Build reliable software","8.1k members"],["🧩","Indie makers","Small teams, big ideas","5.6k members"],["📷","Street photography","Stories in the everyday","3.2k members"],["🎮","Cozy games","Playful worlds, kind people","6.7k members"],["♻️","Repair culture","Make things last longer","1.9k members"]].map(x=>`<div class="tile"><div class="tile-art">${x[0]}</div><div class="tile-body"><b>${x[1]}</b><small>${x[2]}<br>${x[3]}</small><button class="soft" style="margin-top:10px">Follow topic</button></div></div>`).join("")}</div>`;
}

function boards(){return `${header("Your boards.","Save the good stuff. Organize it your way.",'<button class="primary" id="newBoard">＋ New board</button>')}<input class="search" id="boardSearch" placeholder="Search saved items…" style="width:100%;margin-bottom:15px"><div class="grid board-grid" id="boardGrid">${[["✦","Inspiration","12 saves"],["▤","Tutorials","8 saves"],["🍋","Recipes","5 saves"],["🎮","Game ideas","3 saves"]].map(x=>`<div class="board"><div class="board-art">${x[0]}</div><div><b>${x[1]}</b><small>${x[2]}</small></div></div>`).join("")}</div><h3 style="margin-top:28px">Saved posts</h3>${[...serverSavedPosts,...posts.filter(p=>!p._server&&saved.includes(p.id))].map(postCard).join("")||'<div class="empty">Your saved collection starts here.<br>Save a post from the feed to keep it.</div>'}`}
function communities(){return `${header("Communities.","Shared spaces, built around doing things.")}${[["🦀","Rustaceans","Code, systems, and crab appreciation","1.8k members","8 online"],["✳","Design Club","Make things clearer and kinder","920 members","3 online"],["🎮","Indie Arcade","Small games, big imagination","2.1k members","14 online"]].map(c=>`<div class="community"><div class="room-icon">${c[0]}</div><div><b>${c[1]}</b><small>${c[2]}<br>${c[3]} · ${c[4]}</small></div><button class="soft" data-join="${c[1]}">Open</button></div>`).join("")}<div class="panel-card"><b>Rustaceans · #lounge</b><p class="sub">Drop-in voice · 8 hanging out</p><div class="video-player" style="aspect-ratio:16/5;font-size:14px">▣　Screen share preview · Mira's terminal</div><button class="primary" id="joinVoice">Join voice room</button><h3>Text channels</h3><p class="sub"># general　　# guides　　# show-and-tell</p><h3>Forum · indexed Q&A</h3><p class="sub">How do you structure async workers? · 12 replies</p><p class="sub">Favorite Rust learning resources? · 28 replies</p></div>`}
function dms(){return `${header("Messages.","Direct conversations, without the noise.")}<div class="chat"><div class="chat-list">${["Mira Chen","Theo Park","Nadia Flores"].map((n,i)=>`<button class="chat-person ${activeChat===n?"active":""}" data-chat="${n}"><div class="avatar">${n[0]}</div>${n}</button>`).join("")}</div><div class="chat-body"><b>${activeChat}</b><div class="sub">End-to-end encryption is not enabled in this prototype.</div><div class="messages" id="messages">${messages.map((m,i)=>`<div class="bubble ${i%2?"mine":""}">${esc(m)}</div>`).join("")}</div><div class="send"><input id="messageInput" placeholder="Write a message…"><button class="primary" id="sendMessage">Send</button></div><div class="sub" style="margin-top:8px">＋ Attach file　　◉ Voice note (demo)</div></div></div>`}

// KATZ MUSIC WORKSPACE
let musicLoadVersion = 0;

function music(){
  return `${header("Katz Music","Your artist space. Upload masters, manage releases, and track processing.")}<div id="musicContent"><div class="empty">Loading your music workspace…</div></div>`;
}

async function musicApi(path, options={}){
  const response = await fetch("http://127.0.0.1:3000"+path,{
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

function musicReleaseCard(release){
  const tracks = release.tracks||[];
  const tracksHtml = tracks.length ? tracks.map(track=>`
    <div class="music-track">
      <div class="music-track-number">${track.disc_number||1}.${track.track_number}</div>
      <div class="music-track-info"><b>${esc(track.title)}</b><small>${esc(track.source_format||"audio").toUpperCase()} · ${track.duration_ms ? (track.duration_ms/1000).toFixed(1)+" sec" : "Duration pending"}</small></div>
      <span class="music-status ${track.status==="ready"?"ready":""}">${esc(track.status)}</span>
      ${track.status==="ready"?`<button class="soft" type="button" data-add-playlist-content data-content-type="track" data-content-id="${Number(track.id)}">＋ Playlist</button>`:""}
    </div>`).join("") : '<p class="sub">No tracks uploaded yet.</p>';

  return `<article class="music-release">
    <div class="music-release-head">
      <div><h3>${esc(release.title)}</h3><p class="sub">${esc(release.release_type)} · ${esc(release.visibility)} · ${esc(release.status)}</p></div>
      <div class="music-release-actions">
        ${(release.status==="draft" || release.status==="processing")
          ? `<button class="primary" type="button" data-music-publish="${Number(release.id)}">Publish release</button>`
          : ""}
        <button class="soft" type="button" data-music-refresh="${release.id}">↻ Refresh</button>
      </div>
    </div>
    <p class="music-feedback" data-publish-feedback="${Number(release.id)}"></p>
    ${release.cover_url?`<img class="music-cover-preview" crossorigin="use-credentials" src="http://127.0.0.1:3000${release.cover_url}" alt="Cover art for ${esc(release.title)}">`:""}
    ${release.status==="draft"?`<form class="music-cover-form" data-cover-release="${release.id}"><label>Release cover <input class="search" type="file" name="file" accept=".jpg,.jpeg,.png,.webp,image/jpeg,image/png,image/webp" required></label><p class="sub">JPEG, PNG or WebP · maximum 8 MiB.</p><button class="soft" type="submit">Upload cover art</button><span class="music-feedback" data-cover-feedback></span></form>`:""}
    ${release.description?`<p class="sub">${esc(release.description)}</p>`:""}
    <div class="music-track-list">${tracksHtml}</div>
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
              ${video.status==="ready" ? `<a class="soft" href="http://127.0.0.1:3000/v1/videos/${Number(video.video_id)}/stream" target="_blank" rel="noopener">Open video</a>` : ""}
            </article>
          `).join("") : '<p class="sub">No music videos uploaded yet.</p>'}
        </div>
      </section>` : "";

    root.innerHTML = musicArtistForm(artist) +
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
            <button class="primary" type="submit">Create draft release</button>
            <span class="music-feedback" id="musicReleaseFeedback"></span>
          </form>
        </section>` : `
        <section class="music-panel"><div class="empty">Create your artist profile first. Then you can start a release and upload tracks.</div></section>`) +
      `<section class="music-panel"><div class="music-section-head"><div><h2>Your releases</h2><p class="sub">${detailed.length} release${detailed.length===1?"":"s"}</p></div><button class="soft" id="musicReload">↻ Reload</button></div>
      ${detailed.length?detailed.map(musicReleaseCard).join(""):'<div class="empty">No releases yet. Create your first draft above.</div>'}</section>` + musicVideoSection;

    wireMusic();
  }catch(error){
    if(version!==musicLoadVersion || tab!=="Music") return;
    root.innerHTML=`<div class="empty">Could not load Music: ${esc(error.message)}<br><button class="soft" id="musicRetry" style="margin-top:12px">Try again</button></div>`;
    $("#musicRetry")?.addEventListener("click",loadMusicData);
  }
}

function wireMusic(){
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
          visibility:$("#musicReleaseVisibility").value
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

function render(){let views={Home:home,Watch:watch,Explore:explore,Boards:boards,Communities:communities,DMs:dms,Music:music,Playlists:playlists,Playlist:playlistDetail,Shorts:shorts,Channel:creatorChannelPage};$("#view").innerHTML=views[tab]();$("#crumb").textContent=tab==="Home"?"Home / "+feed:tab==="Playlist"?"Playlists / "+(activePlaylistData?.playlist?.title||"Playlist"):tab;wire();wirePlaylistUI();if(tab==="Music")loadMusicData();if(tab==="Playlists")loadPlaylistLibrary();if(tab==="Shorts")loadShorts();if(tab==="Watch"||tab==="Explore")loadDiscoveryVideos();if(tab==="Channel"&&creatorChannelSection==="Videos")loadChannelVideos()}
function modal(html){$("#modalContent").innerHTML=html;$("#modal").classList.add("show")}
function closeModal(){$("#modal").classList.remove("show")}

async function refreshMyAvatar(){
  if(!authUser?.username) return;
  try{
    const response=await fetch(
      "http://127.0.0.1:3000/v1/profiles/"+encodeURIComponent(authUser.username),
      {credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"}
    );
    if(!response.ok) return;
    const profile=await response.json();
    authUser.avatar_url=profile.avatar_url||null;
    authUser.display_name=profile.display_name||authUser.username;
  }catch(error){
    console.warn("Could not load profile avatar:",error);
  }
}

async function restoreAuthSession(){
  try{
    const response=await fetch("http://127.0.0.1:3000/v1/auth/me",{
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
  updateAccountButton();
  await loadFollowingFeed();

}

function updateAccountButton(){
  const button=$("#accountButton");
  if(button) button.textContent=authUser?"@"+authUser.username:"Sign in";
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
      const response=await fetch("http://127.0.0.1:3000/v1/auth/resend-verification",{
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
        `http://127.0.0.1:3000/v1/auth/${registering?"register":"login"}`,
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

      if(!data.user) throw new Error("Incomplete session response.");
      authUser=data.user;
      await loadSocialState();
      await refreshMyAvatar();
      updateAccountButton();
      closeModal();
      await loadFollowingFeed();
      if(tab==="Home") render();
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
      const response=await fetch("http://127.0.0.1:3000/v1/auth/forgot-password",{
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
      const response=await fetch("http://127.0.0.1:3000/v1/auth/reset-password",{
        method:"POST",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({token,password})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok) throw new Error(data.error||"HTTP "+response.status);
      authUser=null;
      updateAccountButton();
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
    const response=await fetch("http://127.0.0.1:3000/v1/auth/verify-email",{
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
    const base="http://127.0.0.1:3000";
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
    const response=await fetch("http://127.0.0.1:3000"+path,{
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
      "http://127.0.0.1:3000/v1/videos/" + Number(videoId) + "/subtitles";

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
      "http://127.0.0.1:3000/v1/videos/" + Number(videoId) + "/subtitles",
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
            "http://127.0.0.1:3000/v1/videos/" +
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
            "http://127.0.0.1:3000/v1/videos/" +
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
    <p class="sub">${esc(title || "Video")} · WebVTT subtitle tracks</p>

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
      <label>WebVTT subtitle file
        <input class="search" type="file" name="file"
          accept=".vtt,text/vtt" required>
      </label>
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
        "http://127.0.0.1:3000/v1/videos/" + id + "/subtitles",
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
    (channelLibraryCategory==="normal" && !v.is_short) ||
    (channelLibraryCategory==="shorts" && v.is_short);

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
    emptyMessage="Your livestreams will appear here. Stream publishing and archived livestreams are coming next.";
  }else if(channelLibraryCategory==="shorts"){
    emptyMessage="No Shorts here yet. Upload a portrait video and choose Short as its type.";
  }else if(channelLibraryCategory==="normal"){
    emptyMessage="No normal videos here yet. Upload a video and choose Normal Video as its type.";
  }else if(!own){
    emptyMessage="No public videos published yet.";
  }

  const cards=ready.map(v=>`
    <article class="channel-video-card">
      <button class="channel-video-thumb" data-video-play="${Number(v.id)}" aria-label="Play ${esc(v.title)}">
        <img src="http://127.0.0.1:3000/v1/videos/${Number(v.id)}/poster" alt="" loading="lazy">
        <span class="channel-video-play">▶</span>
      </button>
      <div class="channel-video-info">
        <b>${esc(v.title)}</b>
        <p class="sub">${channelVideoDuration(v.duration_ms)} · ${esc(v.visibility)}</p>
        ${own?`<label class="video-visibility-control">Visibility
          <select class="search" data-video-visibility="${Number(v.id)}">
            <option value="private" ${v.visibility==="private"?"selected":""}>Private</option>
            <option value="unlisted" ${v.visibility==="unlisted"?"selected":""}>Unlisted</option>
            <option value="public" ${v.visibility==="public"?"selected":""}>Public</option>
          </select>
        </label>`:""}
        ${v.description?`<p>${esc(v.description)}</p>`:""}
        ${v.visibility==="public"?`<button class="soft" type="button" data-add-playlist-content data-content-type="video" data-content-id="${Number(v.id)}">＋ Add to playlist</button>`:""}
        ${own?`<button class="soft" type="button" data-video-subtitles="${Number(v.id)}">Subtitles</button>`:""}
        ${own?`<button class="soft channel-video-remove" data-video-remove="${Number(v.id)}">Remove video</button>`:""}
      </div>
    </article>
  `).join("");

  const pendingHtml=pending.map(v=>`
    <div class="channel-video-pending">
      <div><b>${esc(v.title)}</b><p class="sub">${v.status==="failed"?"Processing failed":"Processing video"} · ${esc(v.visibility)}</p>
        <label class="video-visibility-control">Visibility
          <select class="search" data-video-visibility="${Number(v.id)}">
            <option value="private" ${v.visibility==="private"?"selected":""}>Private</option>
            <option value="unlisted" ${v.visibility==="unlisted"?"selected":""}>Unlisted</option>
            <option value="public" ${v.visibility==="public"?"selected":""}>Public</option>
          </select>
        </label>
      </div>
      ${v.status==="failed"?`<span class="sub">Upload again to retry</span>`:'<span class="sub">Queued</span>'}
      <button class="soft" data-video-remove="${Number(v.id)}">Remove</button>
    </div>
  `).join("");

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
          <p class="sub">Attach a WebVTT (.vtt) subtitle file during upload. Maximum 2 MB.</p>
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
              accept=".vtt,text/vtt">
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
  ${pendingHtml}
  ${cards?`<div class="channel-video-grid">${cards}</div>`:(!pendingHtml?`<div class="empty">${emptyMessage}</div>`:"")}`;
}


async function loadVideoSocial(id){
  const root=$("#videoSocial");
  if(!root) return;

  root.innerHTML='<p class="sub">Loading comments and reactions…</p>';

  try{
    const base="http://127.0.0.1:3000/v1/videos/"+Number(id);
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

function creatorChannelPage(){
  const d=creatorChannelData;
  if(!d?.channel) return '<div class="empty">No channel selected.</div>';

  const p=d.channel, profile=d.profile||{};
  const own=!!authUser &&
    authUser.username.toLowerCase()===p.username.toLowerCase();

  const avatar=p.avatar_url
    ? `<img class="channel-avatar" src="${esc(p.avatar_url)}" alt="">`
    : `<div class="channel-avatar channel-avatar-fallback">${
        esc((p.display_name||p.username).slice(0,1).toUpperCase())
      }</div>`;

  const sections=["Posts","Videos","Live","Music","About"];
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
               <img class="discovery-video-poster" src="http://127.0.0.1:3000/v1/videos/${Number(v.video_id)}/poster" alt="" loading="lazy">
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
            ? `<img class="channel-release-cover" src="http://127.0.0.1:3000${esc(r.cover_url)}" alt="">`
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

  return `<section class="creator-channel">
    <div class="channel-banner"></div>
    <div class="channel-identity">
      ${avatar}
      <div class="channel-identity-text">
        <h1>${esc(p.display_name)}</h1>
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
      <p class="sub" id="profileEditError" role="alert"></p>
      <button class="primary" id="profileSave" type="submit">Save profile</button>
    </form>`);
  $("#profileEditClose").onclick=()=>openProfile(profile.username);
  $("#profileEditForm").addEventListener("submit",async event=>{
    event.preventDefault();
    const button=$("#profileSave");
    const errorBox=$("#profileEditError");
    button.disabled=true;
    button.textContent="Saving…";
    errorBox.textContent="";
    try{
      const response=await fetch("http://127.0.0.1:3000/v1/profile",{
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
    const response=await fetch("http://127.0.0.1:3000/v1/notifications",{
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
      `http://127.0.0.1:3000/v1/posts/${encodeURIComponent(postId)}`,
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
    quote:"quoted your post"
  };

  const content=rows.length?rows.map(item=>`
    <div class="notification-item ${item.read_at?"":"unread"}">
      <div class="notification-copy">
        <button class="notification-actor" data-notification-profile="${esc(item.actor_username)}">${esc(item.actor_display_name||item.actor_username)}</button>
        ${esc(labels[item.kind]||"interacted with you")}
        <div class="notification-date">${esc(item.created_at||"")}</div>
      </div>
      ${item.post_id?`<button class="soft notification-post" data-notification-post="${Number(item.post_id)}" data-notification-comment="${Number(item.comment_id||0)}">View post</button>`:""}
    </div>`).join(""):`<p class="sub notification-empty">You're all caught up. No new notifications.</p>`;

  modal(`<button class="modal-close" id="closeNotifications">×</button>
    <h2>Notifications</h2>
    <div class="notification-list">${content}</div>`);

  $("#closeNotifications").onclick=closeModal;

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

  try{
    const response=await fetch("http://127.0.0.1:3000/v1/notifications/read",{
      method:"POST",
      credentials:"include",
      headers:{"Accept":"application/json"}
    });
    if(!response.ok) throw new Error("Could not mark notifications read.");
    unreadNotificationCount=0;
    updateNotificationBadge();
    $$(".notification-item.unread").forEach(el=>el.classList.remove("unread"));
  }catch(error){
    console.warn("Could not mark notifications read:",error);
  }
}

function showAccount(){
  if(!authUser){
    showAuthModal("login");
    return;
  }
  modal(`<button class="modal-close" id="accountClose">×</button>
    <h2>@${esc(authUser.username)}</h2>
    <p class="sub">${esc(authUser.email)}</p>
    <button class="primary" id="openMyProfile">View my profile</button>
    <button class="soft" id="signOut" style="margin-left:8px">Sign out</button>`);

  $("#accountClose").onclick=closeModal;
  $("#openMyProfile").onclick=()=>openProfile(authUser.username);
  $("#signOut").onclick=async()=>{
    try{
      await fetch("http://127.0.0.1:3000/v1/auth/logout",{
        method:"POST",
        credentials:"include"
      });
    }catch(error){
      console.warn("Sign-out request failed:",error);
    }
    authUser=null;
    unreadNotificationCount=0;
    updateNotificationBadge();
    serverLikedIds=new Set();serverSavedIds=new Set();serverRepostedIds=new Set();serverSavedPosts=[];
    followingPosts=[];
    followingFeedError="";
    updateAccountButton();
    closeModal();
    if(tab==="Home") render();
  };
}


async function loadSocialState(){
  serverLikedIds=new Set();
  serverSavedIds=new Set();
  serverRepostedIds=new Set();
  serverSavedPosts=[];
  if(!authUser) return;

  try{
    const [stateResponse,savedResponse]=await Promise.all([
      fetch("http://127.0.0.1:3000/v1/social/state",{
        credentials:"include",headers:{"Accept":"application/json"},cache:"no-store"
      }),
      fetch("http://127.0.0.1:3000/v1/saved",{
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
        const response=await fetch(`http://127.0.0.1:3000/v1/posts/${postId}/comments`,{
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
    const response=await fetch(`http://127.0.0.1:3000/v1/posts/${postId}/comments`,{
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

function wire(){
$("#accountButton") && ($("#accountButton").onclick=showAccount);
$("#notificationsButton") && ($("#notificationsButton").onclick=showNotifications);

$$(".profile, .top-actions .avatar.me").forEach(el=>{
  el.style.cursor="pointer";
  el.setAttribute("role","button");
  el.setAttribute("tabindex","0");
  el.addEventListener("click",showAccount);
  el.addEventListener("keydown",event=>{
    if(event.key==="Enter" || event.key===" "){
      event.preventDefault();
      showAccount();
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
    if(!subtitleFile.name.toLowerCase().endsWith(".vtt")){
      message.textContent="Subtitle files must use the .vtt format.";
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

    const response=await fetch("http://127.0.0.1:3000/v1/videos",{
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
          "http://127.0.0.1:3000/v1/videos/"+videoId+"/subtitles",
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

$$("[data-video-subtitles]").forEach(button=>{
  button.addEventListener("click",()=>{
    const id=Number(button.dataset.videoSubtitles);
    const video=channelVideosData.find(v=>Number(v.id)===id);
    openVideoSubtitleManager(id,video?.title||"Video");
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
        "http://127.0.0.1:3000/v1/videos/"+id+"/visibility",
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

$$("[data-video-remove]").forEach(button=>{
  button.addEventListener("click",async()=>{
    const id=Number(button.dataset.videoRemove);
    if(!Number.isSafeInteger(id)||!confirm("Remove this video from your channel?")) return;
    button.disabled=true;
    try{
      const response=await fetch("http://127.0.0.1:3000/v1/videos/"+id,{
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

$$("[data-channel-tab]").forEach(b=>{
  b.onclick=()=>{creatorChannelSection=b.dataset.channelTab;render()};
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
      "http://127.0.0.1:3000/v1/profiles/"+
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
      const response=await fetch("http://127.0.0.1:3000/v1/posts",{
        method:"POST",
        credentials:"include",
        headers:{"Content-Type":"application/json"},
        body:JSON.stringify({text:t,tags:""})
      });
      const data=await response.json().catch(()=>({}));
      if(!response.ok){
        if(response.status===401){
          authUser=null;
          updateAccountButton();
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
    const response=await fetch(`http://127.0.0.1:3000/v1/posts/${id}/like`,{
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
    const response=await fetch(`http://127.0.0.1:3000/v1/posts/${id}/save`,{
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
      const response=await fetch("http://127.0.0.1:3000/v1/posts",{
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
    const response=await fetch(`http://127.0.0.1:3000/v1/posts/${id}/repost`,{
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
        const response=await fetch(`http://127.0.0.1:3000/v1/posts/${id}`,{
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
$("#settingsOpen").onclick=()=>modal(`<button class="modal-close" id="close">×</button><h2>Your Katz-box</h2><p class="sub">Choose the internet you want to see.</p>${[["stories","Stories bar","Hide ephemeral stories"],["notes","Community notes","Show reader-added context"],["video","Video hub","Show long-form video"],["shorts","Short-form video","Keep short-form video out of your experience"],["ai","AI-generated content","Show AI-labeled content"],["discovery","Algorithmic discovery","Opt in to interest-based recommendations"],["strict","Strict privacy relay","Route supported requests through a privacy relay (demo toggle)"]].map(x=>`<label class="setting"><span><b>${x[1]}</b><small>${x[2]}</small></span><input class="switch" type="checkbox" data-setting="${x[0]}" ${settings[x[0]]?"checked":""}></label>`).join("")}<p class="sub">Privacy controls shown here are prototype preferences only; they do not configure network routing.</p>`);
$("#modalContent").addEventListener("change",e=>{if(e.target.dataset.setting)settings[e.target.dataset.setting]=e.target.checked});
$("#modal").addEventListener("click",e=>{if(e.target.id==="modal")closeModal()});
$("#disconnect").onclick=()=>alert("Disconnected from voice room (prototype).");
$$("[data-toggle]").forEach(b=>b.onclick=()=>{b.classList.toggle("active");b.style.color=b.classList.contains("active")?"var(--accent)":""});
render();
handleAuthLink();
restoreAuthSession();

// Load the authenticated, chronological Following feed.
async function loadFollowingFeed() {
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

    try {
        const response = await fetch("http://127.0.0.1:3000/v1/feed/following", {
            method: "GET",
            credentials: "include",
            headers: { "Accept": "application/json" },
            cache: "no-store"
        });

        const data = await response.json().catch(() => ({}));
        if (!response.ok) {
            if (response.status === 401) {
                authUser = null;
                updateAccountButton();
                throw new Error("Your session expired. Please sign in again.");
            }
            throw new Error(data.error || "Could not load your Following feed.");
        }

        followingPosts = data.map(post => ({...post, _server:true}));
    } catch (error) {
        followingFeedError = error.message || "Could not load your Following feed.";
        followingPosts = [];
    } finally {
        followingFeedLoading = false;
        if (tab === "Home" && feed === "Following") render();
    }
}

// Load posts from the Rust API.
async function loadApiPosts() {
    try {
        const response = await fetch("http://127.0.0.1:3000/v1/posts", {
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
        const response = await fetch("http://127.0.0.1:3000/health", {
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
