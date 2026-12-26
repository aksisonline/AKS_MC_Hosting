package com.psychos.edition;

import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.ImageWidget;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerList;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

public class PsychosEdition implements ClientModInitializer {
	// Where the psychos app listens on the player's own computer
	private static final String ADDRESS = "localhost:25565";
	private static final Identifier LOGO = Identifier.fromNamespaceAndPath("psychos-edition", "textures/logo.png");

	private static ImageWidget logo() {
		ImageWidget logo = ImageWidget.texture(96, 21, LOGO, 96, 21);
		logo.setPosition(6, 6);
		return logo;
	}

	@Override
	public void onInitializeClient() {
		ClientLifecycleEvents.CLIENT_STARTED.register(PsychosEdition::addServer);
		ScreenEvents.AFTER_INIT.register((client, screen, width, height) -> {
			if (screen instanceof TitleScreen) {
				// The logo in the top left corner, "EDITION" under it
				Screens.getWidgets(screen).add(logo());
				Component title = Component.literal("MINECRAFT - PSYCHOS EDITION");
				int w = client.font.width(title);
				StringWidget text = new StringWidget((width - w) / 2, 4, w, 10, title, client.font);
				Screens.getWidgets(screen).add(text);
			}
		});
	}

	private static void addServer(Minecraft client) {
		ServerList servers = new ServerList(client);
		servers.load();
		for (int i = 0; i < servers.size(); i++) {
			if (servers.get(i).ip.equals(ADDRESS)) {
				return;
			}
		}
		servers.add(new ServerData("psychos", ADDRESS, ServerData.Type.OTHER), false);
		servers.save();
	}
}
