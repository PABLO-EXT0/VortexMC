package space.vortexmc.client.cheats;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderSet;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.tags.BlockItemTags;
import net.minecraft.tags.FluidTags;
import net.minecraft.tags.TagKey;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;

/**
 * The blocks that stay visible under X-ray. Everything else is drawn as air. The set is built once, after the
 * registries load, and is never changed, so the chunk compile threads can read it without locks.
 */
public final class XrayBlocks {
    private static final Set<Block> VISIBLE = build();

    private XrayBlocks() {
    }

    /** True when a block state stays visible under X-ray. */
    public static boolean isVisible(BlockState state) {
        return VISIBLE.contains(state.getBlock());
    }

    /** True when a fluid stays visible under X-ray. Only lava does. */
    public static boolean isVisibleFluid(FluidState fluid) {
        return fluid.is(FluidTags.LAVA);
    }

    private static Set<Block> build() {
        Set<Block> blocks = new HashSet<>();
        List<TagKey<Block>> ores = List.of(
            BlockItemTags.COAL_ORES.block(),
            BlockItemTags.COPPER_ORES.block(),
            BlockItemTags.IRON_ORES.block(),
            BlockItemTags.GOLD_ORES.block(),
            BlockItemTags.REDSTONE_ORES.block(),
            BlockItemTags.LAPIS_ORES.block(),
            BlockItemTags.DIAMOND_ORES.block(),
            BlockItemTags.EMERALD_ORES.block());
        for (TagKey<Block> tag : ores) {
            BuiltInRegistries.BLOCK.get(tag).ifPresent(set -> addAll(blocks, set));
        }
        blocks.add(Blocks.NETHER_QUARTZ_ORE);
        blocks.add(Blocks.NETHER_GOLD_ORE);
        blocks.add(Blocks.ANCIENT_DEBRIS);
        blocks.add(Blocks.RAW_IRON_BLOCK);
        blocks.add(Blocks.RAW_COPPER_BLOCK);
        blocks.add(Blocks.RAW_GOLD_BLOCK);
        blocks.add(Blocks.AMETHYST_CLUSTER);
        blocks.add(Blocks.BUDDING_AMETHYST);
        blocks.add(Blocks.CHEST);
        blocks.add(Blocks.TRAPPED_CHEST);
        blocks.add(Blocks.BARREL);
        blocks.add(Blocks.ENDER_CHEST);
        blocks.add(Blocks.SPAWNER);
        blocks.add(Blocks.TRIAL_SPAWNER);
        blocks.add(Blocks.VAULT);
        blocks.add(Blocks.END_PORTAL_FRAME);
        blocks.add(Blocks.END_PORTAL);
        blocks.add(Blocks.NETHER_PORTAL);
        blocks.add(Blocks.LAVA);
        return Set.copyOf(blocks);
    }

    private static void addAll(Set<Block> target, HolderSet<Block> holders) {
        for (Holder<Block> holder : holders) {
            target.add(holder.value());
        }
    }
}
