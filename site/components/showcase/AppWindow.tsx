import {
  BellSimple,
  CalendarBlank,
  CaretDown,
  ChatCircleDots,
  GearSix,
  Gif,
  Hash,
  Lock,
  MagnifyingGlass,
  Microphone,
  Plus,
  PlusCircle,
  Smiley,
  SpeakerHigh,
  Sticker,
  Users,
  UsersThree,
  Waveform,
} from "@phosphor-icons/react/ssr";
import {
  CHANNELS,
  DIVIDER,
  GUILD,
  HERO_LABEL,
  HERO_MESSAGES,
  HERO_TYPING,
  ME,
  ME_CARD,
  MEMBER_GROUPS,
  OFFLINE,
  PEOPLE,
  RAIL,
  TOPIC,
} from "@/lib/showcase";
import Avatar from "./Avatar";
import Badge from "./Badge";
import Banner from "./Banner";
import { MessageView, Typing } from "./MessageView";

function TitleBar() {
  return (
    <div className="win-bar">
      <div className="win-lights">
        <span />
        <span />
        <span />
        <img src="/icon.svg" alt="" width={18} height={18} />
      </div>
      <div className="win-title">{GUILD.name}</div>
      <div className="win-tools">
        <span className="win-tool">
          <BellSimple size={16} />
        </span>
        <span className="win-me">
          <Avatar who={ME} size={24} />
          {PEOPLE[ME].name}
          <span className="dot-up" />
        </span>
      </div>
    </div>
  );
}

export function Rail() {
  return (
    <div className="rail">
      <span className="rail-grip">····</span>
      <div className="rail-item">
        <span className="rail-dms">
          <ChatCircleDots size={20} />
          <span className="rail-count">{RAIL.unreadDms}</span>
        </span>
        <span className="rail-label">Messages</span>
      </div>
      <div className="rail-server">
        <span className="rail-host">
          <UsersThree size={18} />
          <span className="rail-host-dot" />
        </span>
        <span className="rail-online">
          <Users size={11} />
          {RAIL.online}
        </span>
        {RAIL.guilds.map((g) => (
          <span key={g.name} className="rail-guild">
            {g.pill ? <span className={`rail-pill rail-pill-${g.pill}`} /> : null}
            <span
              className={`rail-icon${g.round ? " rail-icon-round" : ""}${g.pill === "active" ? " rail-icon-active" : ""}`}
              style={{ backgroundColor: g.tile }}
            >
              {g.emoji}
            </span>
          </span>
        ))}
        <span className="rail-add-guild">
          <Plus size={18} />
        </span>
      </div>
      {RAIL.saved.map((s) => (
        <span key={s.name} className={`rail-saved${s.glyph ? " rail-saved-glyph" : ""}`} style={{ backgroundColor: s.tile }}>
          {s.label}
          <span className="rail-off" />
        </span>
      ))}
      <div className="rail-spacer" />
      <div className="rail-item">
        <span className="rail-add">
          <PlusCircle size={20} />
        </span>
        <span className="rail-label">Add server</span>
      </div>
    </div>
  );
}

export function ChannelList() {
  return (
    <div className="channels">
      <Banner height={96} />
      <div className="channels-head">
        <span>{GUILD.name}</span>
        <CaretDown size={16} />
      </div>
      <div className="channels-list">
        {CHANNELS.map((c) => (
          <div key={c.category}>
            <div className="channels-cat">{c.category.toUpperCase()}</div>
            {c.channels.map((ch) => (
              <div key={ch.name}>
                <div className={`channel${ch.active ? " channel-active" : ""}${ch.unread ? " channel-unread" : ""}`}>
                  <span className="channel-icon">{ch.kind === "text" ? <Hash size={16} /> : <SpeakerHigh size={16} />}</span>
                  <span className="channel-name">{ch.name}</span>
                  {ch.locked ? (
                    <span className="channel-icon">
                      <Lock size={13} />
                    </span>
                  ) : null}
                </div>
                {ch.inside?.map((who) => (
                  <div key={who} className="channel-voice">
                    <Avatar who={who} size={20} />
                    <span className="channel-name">{PEOPLE[who].name}</span>
                    <span className="eq">
                      <Waveform size={13} />
                    </span>
                  </div>
                ))}
              </div>
            ))}
          </div>
        ))}
      </div>
      <div className="me">
        <Avatar who={ME} size={32} status ring="#1f1523" />
        <div className="me-text">
          <span className="me-name">
            {PEOPLE[ME].name} <span>{ME_CARD.role}</span>
          </span>
          <span className="me-key">{ME_CARD.npubShort}</span>
        </div>
        <span className="me-tool">
          <Microphone size={16} />
        </span>
        <span className="me-tool">
          <GearSix size={16} />
        </span>
      </div>
    </div>
  );
}

export function ChatColumn({ compact }: { compact?: boolean }) {
  return (
    <div className="chat">
      <div className="chat-head">
        <span className="chat-hash">
          <Hash size={19} />
        </span>
        <span className="chat-name">{TOPIC.channel}</span>
        <span className="chat-topic">{TOPIC.topic}</span>
        {compact ? null : (
          <>
            <span className="chat-events">
              <CalendarBlank size={15} />
              Events
              <span className="chat-events-count">{TOPIC.events}</span>
            </span>
            <span className="chat-search">
              <MagnifyingGlass size={15} />
              Search
            </span>
            <span className="chat-tool">
              <BellSimple size={17} />
            </span>
          </>
        )}
        <span className="chat-tool chat-tool-on">
          <Users size={17} />
        </span>
      </div>
      <div className="chat-log">
        <div className="chat-divider">
          <span />
          {DIVIDER.toUpperCase()}
          <span />
        </div>
        {HERO_MESSAGES.map((m) => (
          <MessageView key={`${m.who}${m.at}`} m={m} />
        ))}
        <Typing text={HERO_TYPING.text} />
      </div>
      <div className="composer-wrap">
        <div className="composer">
          <span className="composer-tool">
            <PlusCircle size={19} />
          </span>
          <span className="composer-hint">Message #{TOPIC.channel}</span>
          <span className="composer-tool">
            <Gif size={18} />
          </span>
          <span className="composer-tool">
            <Smiley size={18} />
          </span>
          {compact ? null : (
            <>
              <span className="composer-tool">
                <Sticker size={18} />
              </span>
              <span className="composer-tool">
                <Microphone size={18} />
              </span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export function MemberList() {
  const count = MEMBER_GROUPS.reduce((n, g) => n + g.members.length, 0);
  return (
    <div className="members">
      <div className="members-head">
        <span>Members</span>
        <span>{count}</span>
      </div>
      {MEMBER_GROUPS.map((g) => (
        <div key={g.role}>
          <div className="members-cat">
            {g.role.toUpperCase()} · {g.members.length}
          </div>
          {g.members.map(({ who, crown }) => {
            const p = PEOPLE[who];
            return (
              <div key={who} className="member">
                <Avatar who={who} size={30} status ring="var(--panel)" />
                <span className="member-name" style={{ color: p.color }}>
                  {p.name}
                </span>
                {crown ? <span className="member-crown">👑</span> : null}
                {p.kind ? <Badge kind={p.kind} /> : null}
              </div>
            );
          })}
        </div>
      ))}
      <div className="members-cat members-off">▸ OFFLINE · {OFFLINE}</div>
    </div>
  );
}

/** The whole app as a picture; `compact` is the phone's chat column alone. */
export default function AppWindow({ compact }: { compact?: boolean }) {
  if (compact) {
    return (
      <div className="phone" role="img" aria-label={HERO_LABEL}>
        <ChatColumn compact />
      </div>
    );
  }
  return (
    <div className="win" role="img" aria-label={HERO_LABEL}>
      <TitleBar />
      <div className="win-body">
        <Rail />
        <ChannelList />
        <ChatColumn />
        <MemberList />
      </div>
    </div>
  );
}
