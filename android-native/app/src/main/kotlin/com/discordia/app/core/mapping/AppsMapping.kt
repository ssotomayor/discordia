package com.discordia.app.core.mapping

import com.discordia.app.model.ActivityCapability
import com.discordia.app.model.AgentDisclosure
import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.AgentRow
import com.discordia.app.model.AgentRun
import com.discordia.app.model.AgentsPanel
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppInstall
import com.discordia.app.model.AppLookup
import com.discordia.app.model.AppUpdate
import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.CapabilityGrant
import com.discordia.app.model.DiscordImport
import com.discordia.app.model.DiscordImportChannel
import com.discordia.app.model.DiscordImportEmoji
import com.discordia.app.model.DiscordImportPlan
import com.discordia.app.model.DiscordImportProgress
import com.discordia.app.model.DiscordImportRole
import com.discordia.app.model.DiscordImportStep
import com.discordia.app.model.DiscordServer
import com.discordia.app.model.GuildAgent
import com.discordia.app.model.GuildAgents
import com.discordia.app.model.GuildChoice
import com.discordia.app.model.Integrations
import com.discordia.app.model.Intent
import com.discordia.app.model.IntentGrant
import com.discordia.app.model.PermissionGrant
import com.discordia.app.model.PresetChoice
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.model.ServerAgentRow
import com.discordia.app.model.ServerAppRow
import com.discordia.app.model.ServerAppsTab
import com.discordia.app.model.ServerSettingPins
import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import com.discordia.app.ffi.ActivityCapability as FfiActivityCapability
import com.discordia.app.ffi.AgentEditor as FfiAgentEditor
import com.discordia.app.ffi.AgentForm as FfiAgentForm
import com.discordia.app.ffi.AgentLight as FfiAgentLight
import com.discordia.app.ffi.AgentPlace as FfiAgentPlace
import com.discordia.app.ffi.AgentPreset as FfiAgentPreset
import com.discordia.app.ffi.AgentRun as FfiAgentRun
import com.discordia.app.ffi.AgentsPanel as FfiAgentsPanel
import com.discordia.app.ffi.AppConsent as FfiAppConsent
import com.discordia.app.ffi.AppInstall as FfiAppInstall
import com.discordia.app.ffi.AppLookup as FfiAppLookup
import com.discordia.app.ffi.AppsPolicy as FfiAppsPolicy
import com.discordia.app.ffi.DiscordImport as FfiDiscordImport
import com.discordia.app.ffi.DiscordImportPlan as FfiDiscordImportPlan
import com.discordia.app.ffi.DiscordImportStep as FfiDiscordImportStep
import com.discordia.app.ffi.GuildAgents as FfiGuildAgents
import com.discordia.app.ffi.GuildChoice as FfiGuildChoice
import com.discordia.app.ffi.Integrations as FfiIntegrations
import com.discordia.app.ffi.Intent as FfiIntent
import com.discordia.app.ffi.IntentGrant as FfiIntentGrant
import com.discordia.app.ffi.PermissionGrant as FfiPermissionGrant
import com.discordia.app.ffi.PresetChoice as FfiPresetChoice
import com.discordia.app.ffi.ServerAgentEditor as FfiServerAgentEditor
import com.discordia.app.ffi.ServerSettingsChanges as FfiServerSettingsChanges
import com.discordia.app.ffi.ServerSettingsForm as FfiServerSettingsForm
import com.discordia.app.ffi.ServerSettingsSnapshot as FfiServerSettingsSnapshot

// Apps, agents, the operator's server settings and the Discord import: the FFI's records one to one.

fun intent(i: FfiIntent) = when (i) {
    FfiIntent.GUILD_MESSAGES -> Intent.GuildMessages
    FfiIntent.MESSAGE_CONTENT -> Intent.MessageContent
    FfiIntent.REACTIONS -> Intent.Reactions
    FfiIntent.MEMBERS -> Intent.Members
}

fun ffiIntent(i: Intent) = when (i) {
    Intent.GuildMessages -> FfiIntent.GUILD_MESSAGES
    Intent.MessageContent -> FfiIntent.MESSAGE_CONTENT
    Intent.Reactions -> FfiIntent.REACTIONS
    Intent.Members -> FfiIntent.MEMBERS
}

fun capability(c: FfiActivityCapability) = when (c) {
    FfiActivityCapability.USER_READ -> ActivityCapability.UserRead
    FfiActivityCapability.CHANNEL_READ -> ActivityCapability.ChannelRead
    FfiActivityCapability.MESSAGE_SEND -> ActivityCapability.MessageSend
    FfiActivityCapability.INSTANCE -> ActivityCapability.Instance
}

fun permissionGrant(g: FfiPermissionGrant) = PermissionGrant(permission(g.permission), g.label, g.description)

fun intentGrant(g: FfiIntentGrant) = IntentGrant(intent(g.intent), g.label, g.privileged)

fun appConsent(c: FfiAppConsent) = AppConsent(
    botPubkey = c.botPubkey,
    npub = c.npub,
    name = c.name,
    description = c.description,
    icon = c.icon,
    version = c.version.toLong(),
    permissions = c.permissions.map(::permissionGrant),
    intents = c.intents.map(::intentGrant),
    capabilities = c.capabilities.map { CapabilityGrant(capability(it.capability), it.label) },
    maxPlayers = c.maxPlayers.toInt(),
    bundleSha256 = c.bundleSha256,
    commands = c.commands,
    asksNothing = c.asksNothing,
    privileged = c.privileged,
    unreachable = c.unreachable,
    agent = c.agent?.let { AgentDisclosure(it.provider, it.model) },
    blockedBy = c.blockedBy,
    installedVersion = c.installedVersion?.toLong(),
    widens = c.widens,
)

fun appInstall(i: FfiAppInstall) = AppInstall(
    botPubkey = i.botPubkey,
    npub = i.npub,
    name = i.name,
    icon = i.icon,
    version = i.version?.toLong(),
    bundleSha256 = i.bundleSha256,
    permissions = i.permissions.map(::permissionGrant),
    intents = i.intents.map(::intentGrant),
    blockedBy = i.blockedBy,
    update = i.update?.let { AppUpdate(it.version.toLong(), it.asksMore) },
    mayCall = i.mayCall.toInt(),
)

fun appLookup(l: FfiAppLookup): AppLookup = when (l) {
    is FfiAppLookup.Looking -> AppLookup.Looking(l.key)
    is FfiAppLookup.NotOnHost -> AppLookup.NotOnHost(l.key)
    is FfiAppLookup.Refused -> AppLookup.Refused(l.key, l.problem)
    is FfiAppLookup.Found -> AppLookup.Found(appConsent(l.consent))
}

fun integrations(i: FfiIntegrations) = Integrations(
    guildId = i.guildId,
    canManage = i.canManage,
    installs = i.installs.map(::appInstall),
    lookup = i.lookup?.let(::appLookup),
    installable = i.installable.map(::permissionGrant),
    intents = i.intents.map(::intentGrant),
)

fun agentPreset(p: FfiAgentPreset) = when (p) {
    FfiAgentPreset.ANTHROPIC -> AgentPreset.Anthropic
    FfiAgentPreset.OPEN_AI -> AgentPreset.OpenAi
    FfiAgentPreset.OPEN_ROUTER -> AgentPreset.OpenRouter
    FfiAgentPreset.GROQ -> AgentPreset.Groq
    FfiAgentPreset.OLLAMA -> AgentPreset.Ollama
    FfiAgentPreset.CUSTOM -> AgentPreset.Custom
    FfiAgentPreset.ACP -> AgentPreset.Acp
}

fun ffiAgentPreset(p: AgentPreset) = when (p) {
    AgentPreset.Anthropic -> FfiAgentPreset.ANTHROPIC
    AgentPreset.OpenAi -> FfiAgentPreset.OPEN_AI
    AgentPreset.OpenRouter -> FfiAgentPreset.OPEN_ROUTER
    AgentPreset.Groq -> FfiAgentPreset.GROQ
    AgentPreset.Ollama -> FfiAgentPreset.OLLAMA
    AgentPreset.Custom -> FfiAgentPreset.CUSTOM
    AgentPreset.Acp -> FfiAgentPreset.ACP
}

fun agentLight(l: FfiAgentLight) = when (l) {
    FfiAgentLight.OFF -> AgentLight.Off
    FfiAgentLight.BUSY -> AgentLight.Busy
    FfiAgentLight.ON -> AgentLight.On
    FfiAgentLight.FAILED -> AgentLight.Failed
}

fun agentPlace(p: FfiAgentPlace): AgentPlace = when (p) {
    is FfiAgentPlace.Dial -> AgentPlace.Dial(p.url, p.label)
    FfiAgentPlace.SelfHost -> AgentPlace.SelfHost
    FfiAgentPlace.Dms -> AgentPlace.Dms
}

fun ffiAgentPlace(p: AgentPlace): FfiAgentPlace = when (p) {
    is AgentPlace.Dial -> FfiAgentPlace.Dial(p.url, p.label)
    AgentPlace.SelfHost -> FfiAgentPlace.SelfHost
    AgentPlace.Dms -> FfiAgentPlace.Dms
}

fun agentRun(r: FfiAgentRun) = AgentRun(agentPlace(r.place), r.label, agentLight(r.light), r.status)

fun presetChoice(p: FfiPresetChoice) = PresetChoice(agentPreset(p.preset), p.label, p.needsKey, p.editableAddress, p.defaultModel, p.baseUrl)

fun agentsPanel(p: FfiAgentsPanel) = AgentsPanel(
    mine = p.mine.map { AgentRow(it.pubkey, it.name, agentPreset(it.preset), it.model, agentLight(it.light), it.enabled, it.answerDms, it.runs.map(::agentRun)) },
    operator = p.operator,
    server = p.server.map { ServerAgentRow(it.pubkey, it.name, it.model, it.online, it.status) },
    presets = p.presets.map(::presetChoice),
    serverPresets = p.serverPresets.map(::presetChoice),
)

fun agentForm(f: FfiAgentForm) = AgentForm(
    name = f.name,
    prompt = f.prompt,
    preset = agentPreset(f.preset),
    model = f.model,
    baseUrl = f.baseUrl,
    acpCommand = f.acpCommand,
    perMemberPerHour = f.perMemberPerHour.toInt(),
    dailyTokens = f.dailyTokens.toLong(),
    answerDms = f.answerDms,
    dmAllow = f.dmAllow,
    avatar = f.avatar,
    banner = f.banner,
    bio = f.bio,
)

/** A count the form holds below zero goes up as zero: the core raises it to its floor. */
fun ffiAgentForm(f: AgentForm) = FfiAgentForm(
    name = f.name,
    prompt = f.prompt,
    preset = ffiAgentPreset(f.preset),
    model = f.model,
    baseUrl = f.baseUrl,
    acpCommand = f.acpCommand,
    perMemberPerHour = f.perMemberPerHour.coerceAtLeast(0).toUInt(),
    dailyTokens = f.dailyTokens.coerceAtLeast(0).toULong(),
    answerDms = f.answerDms,
    dmAllow = f.dmAllow,
    avatar = f.avatar,
    banner = f.banner,
    bio = f.bio,
)

fun agentEditor(e: FfiAgentEditor) =
    AgentEditor(e.pubkey, agentForm(e.form), e.keySet, e.keyPlaceholder, e.disclosed, e.enabled, e.answersDms, e.runs.map(::agentRun))

fun guildChoice(c: FfiGuildChoice) = GuildChoice(c.guildId, c.name)

fun serverAgentEditor(e: FfiServerAgentEditor) = ServerAgentEditor(
    pubkey = e.pubkey,
    form = agentForm(e.form),
    guilds = e.guilds,
    offered = e.offered,
    guildDailyTokens = e.guildDailyTokens.toLong(),
    keyPlaceholder = e.keyPlaceholder,
    disclosed = e.disclosed,
    status = e.status,
    online = e.online,
    manageable = e.manageable.map(::guildChoice),
)

fun guildAgents(g: FfiGuildAgents) = GuildAgents(g.mine.map { GuildAgent(it.pubkey, it.name, it.model, it.installed) }, g.canAddHere)

fun appsPolicy(p: FfiAppsPolicy) = when (p) {
    FfiAppsPolicy.OPEN -> AppsPolicy.Open
    FfiAppsPolicy.APPROVED -> AppsPolicy.Approved
    FfiAppsPolicy.OFF -> AppsPolicy.Off
}

fun ffiAppsPolicy(p: AppsPolicy) = when (p) {
    AppsPolicy.Open -> FfiAppsPolicy.OPEN
    AppsPolicy.Approved -> FfiAppsPolicy.APPROVED
    AppsPolicy.Off -> FfiAppsPolicy.OFF
}

fun serverSettingsForm(f: FfiServerSettingsForm) = ServerSettingsForm(
    name = f.name,
    description = f.description,
    listedPublic = f.listedPublic,
    lat = f.lat,
    lon = f.lon,
    mediaMb = f.mediaMb,
    uploadKb = f.uploadKb,
    avatarKb = f.avatarKb,
    stickerKb = f.stickerKb,
    fileDays = f.fileDays,
    messageDays = f.messageDays,
    maxGuilds = f.maxGuilds,
    maxTotalGuilds = f.maxTotalGuilds,
    operatorsOnly = f.operatorsOnly,
)

fun ffiServerSettingsForm(f: ServerSettingsForm) = FfiServerSettingsForm(
    name = f.name,
    description = f.description,
    listedPublic = f.listedPublic,
    lat = f.lat,
    lon = f.lon,
    mediaMb = f.mediaMb,
    uploadKb = f.uploadKb,
    avatarKb = f.avatarKb,
    stickerKb = f.stickerKb,
    fileDays = f.fileDays,
    messageDays = f.messageDays,
    maxGuilds = f.maxGuilds,
    maxTotalGuilds = f.maxTotalGuilds,
    operatorsOnly = f.operatorsOnly,
)

fun serverSettingsChanges(c: FfiServerSettingsChanges) = ServerSettingsChanges(c.dirty, c.shortensHistory?.toInt())

fun serverSettingsSnapshot(s: FfiServerSettingsSnapshot) = ServerSettingsSnapshot(
    form = s.form?.let(::serverSettingsForm),
    pinned = s.pinned.let { ServerSettingPins(it.name, it.description, it.listedPublic, it.location, it.mediaMaxBytes) },
    pinHint = s.pinHint,
    publishes = s.publishes,
    mediaUsedMb = s.mediaUsedMb,
    mediaMinMb = s.mediaMinMb.toLong(),
    defaultGuild = s.defaultGuild,
    defaultChoices = s.defaultChoices.map(::guildChoice),
    unlistedDefault = s.unlistedDefault,
    privateDefault = s.privateDefault,
    apps = s.apps?.let { a ->
        ServerAppsTab(appsPolicy(a.policy), a.approved, a.banned, a.installs.map { ServerAppRow(it.guildName, it.botPubkey, it.name, it.agent) })
    },
)

fun discordImportStep(s: FfiDiscordImportStep) = when (s) {
    FfiDiscordImportStep.TOKEN -> DiscordImportStep.Token
    FfiDiscordImportStep.SERVERS -> DiscordImportStep.Servers
    FfiDiscordImportStep.READING -> DiscordImportStep.Reading
    FfiDiscordImportStep.PREVIEW -> DiscordImportStep.Preview
    FfiDiscordImportStep.STARTING -> DiscordImportStep.Starting
    FfiDiscordImportStep.RUNNING -> DiscordImportStep.Running
    FfiDiscordImportStep.DONE -> DiscordImportStep.Done
    FfiDiscordImportStep.FAILED -> DiscordImportStep.Failed
}

fun discordImportPlan(p: FfiDiscordImportPlan) = DiscordImportPlan(
    name = p.name,
    description = p.description,
    icon = p.icon,
    banner = p.banner,
    channels = p.channels.map { DiscordImportChannel(it.name, it.voice, it.topic, it.slowmodeSecs.toInt(), it.readOnly) },
    roles = p.roles.map { DiscordImportRole(it.name, it.color) },
    emojis = p.emojis.map { DiscordImportEmoji(it.shortcode, it.image) },
    skipped = p.skipped,
    writes = p.writes.toInt(),
)

/** The token is never in the record, so it cannot be here either: only [DiscordImport.tokenSet]. */
fun discordImport(d: FfiDiscordImport) = DiscordImport(
    step = discordImportStep(d.step),
    tokenSet = d.tokenSet,
    canFind = d.canFind,
    busy = d.busy,
    error = d.error,
    servers = d.servers.map { DiscordServer(it.id, it.name) },
    reading = d.reading,
    plan = d.plan?.let(::discordImportPlan),
    progress = d.progress?.let { DiscordImportProgress(it.stage, it.done.toInt(), it.total.toInt(), it.percent.toInt()) },
    guildId = d.guildId,
    summary = d.summary,
    failure = d.failure,
    locked = d.locked,
)
