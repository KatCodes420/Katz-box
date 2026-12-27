const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
let authUser = null;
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
function watch(){return `${header("Watch something good.","Long-form ideas, tutorials, and things worth your time.")}<div class="video-player">▶<span style="position:absolute;bottom:14px;left:16px;font-size:11px">12:48 / 28:10　 ━━━━━━━━━━━</span></div><h3>Building a tiny Rust API from scratch</h3><div class="sub">Mira Chen · 8.4k views · Open source / Rust</div><p class="post-body">A practical walkthrough of a small, fast service — from routing to graceful shutdown.</p><div class="widget"><b>Chapters</b>${[["00:00","Why keep it small"],["03:14","Project structure"],["08:32","Axum routes"],["16:05","Testing and shipping"],["23:40","What comes next"]].map((c,i)=>`<button class="chapter" data-seek="${[0,194,512,965,1420][i]}"><span>${c[0]}　${c[1]}</span><span>↗</span></button>`).join("")}</div><div class="page-head" style="margin-top:25px"><h2>More to explore</h2><button class="soft" id="videoShape">↔ Switch aspect</button></div><div class="grid">${[["🛠️","A calmer terminal workflow","18:32"],["🌱","Growing a tiny garden","09:14"],["🎮","Indie game devlog #08","21:06"],["🎨","Color systems that scale","14:42"]].map(v=>`<div class="tile"><div class="tile-art">${v[0]}</div><div class="tile-body"><b>${v[1]}</b><small> ${v[2]} · Creator video</small></div></div>`).join("")}</div>`}
function explore(){return `${header("Find your people.","Interest-led discovery. No outrage treadmill.",'<button class="soft" id="discoveryToggle">${settings.discovery?"Discovery on":"Hide algorithmic discovery"}</button>')}<div class="tabs"><button class="tab active">For your interests</button><button class="tab" id="aiToggle">${settings.ai?"AI content visible":"AI content hidden"}</button><button class="tab">Latest</button></div>${settings.discovery?`<div class="note">Opt-in discovery is enabled. Suggestions are based on selected interests, not engagement bait.</div>`:`<div class="note">Discovery is paused. You're seeing followed topics and community-curated picks only.</div>`}<div class="grid">${[["🌿","Slow living","Thoughtful routines & spaces","2.4k members"],["🦀","Rust & systems","Build reliable software","8.1k members"],["🧩","Indie makers","Small teams, big ideas","5.6k members"],["📷","Street photography","Stories in the everyday","3.2k members"],["🎮","Cozy games","Playful worlds, kind people","6.7k members"],["♻️","Repair culture","Make things last longer","1.9k members"]].map((x,i)=>`<div class="tile"><div class="tile-art">${x[0]}</div><div class="tile-body"><b>${x[1]}</b><small>${x[2]}<br>${x[3]}</small><button class="soft" style="margin-top:10px">Follow topic</button></div></div>`).join("")}</div>`}
function boards(){return `${header("Your boards.","Save the good stuff. Organize it your way.",'<button class="primary" id="newBoard">＋ New board</button>')}<input class="search" id="boardSearch" placeholder="Search saved items…" style="width:100%;margin-bottom:15px"><div class="grid board-grid" id="boardGrid">${[["✦","Inspiration","12 saves"],["▤","Tutorials","8 saves"],["🍋","Recipes","5 saves"],["🎮","Game ideas","3 saves"]].map(x=>`<div class="board"><div class="board-art">${x[0]}</div><div><b>${x[1]}</b><small>${x[2]}</small></div></div>`).join("")}</div><h3 style="margin-top:28px">Saved posts</h3>${[...serverSavedPosts,...posts.filter(p=>!p._server&&saved.includes(p.id))].map(postCard).join("")||'<div class="empty">Your saved collection starts here.<br>Save a post from the feed to keep it.</div>'}`}
function communities(){return `${header("Communities.","Shared spaces, built around doing things.")}${[["🦀","Rustaceans","Code, systems, and crab appreciation","1.8k members","8 online"],["✳","Design Club","Make things clearer and kinder","920 members","3 online"],["🎮","Indie Arcade","Small games, big imagination","2.1k members","14 online"]].map(c=>`<div class="community"><div class="room-icon">${c[0]}</div><div><b>${c[1]}</b><small>${c[2]}<br>${c[3]} · ${c[4]}</small></div><button class="soft" data-join="${c[1]}">Open</button></div>`).join("")}<div class="panel-card"><b>Rustaceans · #lounge</b><p class="sub">Drop-in voice · 8 hanging out</p><div class="video-player" style="aspect-ratio:16/5;font-size:14px">▣　Screen share preview · Mira's terminal</div><button class="primary" id="joinVoice">Join voice room</button><h3>Text channels</h3><p class="sub"># general　　# guides　　# show-and-tell</p><h3>Forum · indexed Q&A</h3><p class="sub">How do you structure async workers? · 12 replies</p><p class="sub">Favorite Rust learning resources? · 28 replies</p></div>`}
function dms(){return `${header("Messages.","Direct conversations, without the noise.")}<div class="chat"><div class="chat-list">${["Mira Chen","Theo Park","Nadia Flores"].map((n,i)=>`<button class="chat-person ${activeChat===n?"active":""}" data-chat="${n}"><div class="avatar">${n[0]}</div>${n}</button>`).join("")}</div><div class="chat-body"><b>${activeChat}</b><div class="sub">End-to-end encryption is not enabled in this prototype.</div><div class="messages" id="messages">${messages.map((m,i)=>`<div class="bubble ${i%2?"mine":""}">${esc(m)}</div>`).join("")}</div><div class="send"><input id="messageInput" placeholder="Write a message…"><button class="primary" id="sendMessage">Send</button></div><div class="sub" style="margin-top:8px">＋ Attach file　　◉ Voice note (demo)</div></div></div>`}
function render(){let views={Home:home,Watch:watch,Explore:explore,Boards:boards,Communities:communities,DMs:dms};$("#view").innerHTML=views[tab]();$("#crumb").textContent=tab==="Home"?"Home / "+feed:tab;wire()}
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
  modal('<p class="sub">Loading profile…</p>');
  try{
    const response=await fetch("http://127.0.0.1:3000/v1/profiles/"+encodeURIComponent(username),{
      credentials:"include",
      headers:{"Accept":"application/json"},
      cache:"no-store"
    });
    const data=await response.json().catch(()=>({}));
    if(!response.ok) throw new Error(data.error||"Could not load profile.");
    const own=!!authUser && authUser.username.toLowerCase()===data.username.toLowerCase();
    const avatar=data.avatar_url
      ? `<img src="${esc(data.avatar_url)}" alt="" class="profile-avatar-image">`
      : `<div class="profile-avatar-fallback">${esc((data.display_name||data.username).slice(0,1).toUpperCase())}</div>`;

    modal(`<button class="modal-close" id="profileClose">×</button>
      <div class="profile-heading">
        ${avatar}
        <div><h2>${esc(data.display_name)}</h2><p class="sub">@${esc(data.username)}</p></div>
      </div>
      <p class="profile-bio">${esc(data.bio||"No bio yet.")}</p>
      <div class="profile-counts">
        <span><b>${data.following_count}</b> following</span>
        <span><b>${data.follower_count}</b> followers</span>
      </div>
      ${own
        ? '<button class="primary" id="editMyProfile">Edit profile</button>'
        : authUser
          ? `<button class="primary" id="profileFollow">${data.is_following?"Unfollow":"Follow"}</button>`
          : '<p class="sub">Sign in to follow this account.</p>'}
    `);
    $("#profileClose").onclick=closeModal;
    $("#editMyProfile")?.addEventListener("click",()=>showEditProfile(data));
    $("#profileFollow")?.addEventListener("click",async()=>{
      const button=$("#profileFollow");
      button.disabled=true;
      try{
        const response=await fetch(
          "http://127.0.0.1:3000/v1/profiles/"+encodeURIComponent(data.username)+"/follow",
          {method:data.is_following?"DELETE":"POST",credentials:"include"}
        );
        const result=await response.json().catch(()=>({}));
        if(!response.ok) throw new Error(result.error||"Could not update follow status.");
        await loadFollowingFeed();
        openProfile(data.username);
      }catch(error){
        alert(error.message);
        button.disabled=false;
      }
    });
  }catch(error){
    modal(`<button class="modal-close" id="profileClose">×</button>
      <h2>Profile unavailable</h2><p class="sub" role="alert">${esc(error.message)}</p>`);
    $("#profileClose").onclick=closeModal;
  }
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
