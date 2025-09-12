use std::{collections::HashMap, hash::Hash, sync::Arc, time::Instant};

use vulkano::{buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage}, command_buffer::{allocator::StandardCommandBufferAllocator, AutoCommandBufferBuilder, CommandBufferUsage, CopyBufferInfo}, descriptor_set::{allocator::StandardDescriptorSetAllocator, DescriptorSet, WriteDescriptorSet}, device::{physical::PhysicalDevice, Device, DeviceCreateInfo, DeviceExtensions, QueueCreateInfo, QueueFlags}, instance::{Instance, InstanceCreateFlags, InstanceCreateInfo, InstanceExtensions}, memory::allocator::{AllocationCreateInfo, MemoryTypeFilter, StandardMemoryAllocator}, pipeline::{compute::ComputePipelineCreateInfo, layout::PipelineDescriptorSetLayoutCreateInfo, ComputePipeline, Pipeline, PipelineBindPoint, PipelineLayout, PipelineShaderStageCreateInfo}, sync::{self, GpuFuture}, Version, VulkanLibrary};

use crate::{data_type::{HeightStats, PointXYZPadded}, operate_pcd::PointXYZ};

#[derive(Clone, Debug, BufferContents)]
#[repr(C)]
pub struct PointXYZGrid {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub padding: f32,
}

#[derive(Clone, Debug, BufferContents)]
#[repr(C)]
pub struct PointXYZGridXY {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub grid_x: i32,
    pub grid_y: i32,
    pub padding: [f32; 3], // 16 bytes alignment * 2 = 32 bytes
}

#[derive(Clone, Copy, Debug, BufferContents)]
#[repr(C)]
struct Uniform {
    min_xy: [f32; 2],
    inv_grid: f32,
    max_grid_x: f32,
}

fn display_info(device: &PhysicalDevice) {
    println!("=== Physical Devices ===");
    println!("Name: {}", device.properties().device_name);
    println!("Type:            {:?}", device.properties().device_type);
    println!("API Version:     {}", device.api_version());
    println!("Driver Version:  {}", device.properties().driver_version);
    println!("UUID:            {:x?}", device.properties().device_uuid);

    let mem_props = device.memory_properties();
    for (i, heap) in mem_props.memory_heaps.iter().enumerate() {
        println!(
            "  Heap[{}]: size = {} MB, flags = {:?}",
            i,
            heap.size / (1024 * 1024),
            heap.flags
        );
    }

    let properties = device.properties();
    println!(
        "Max work_group_count:  {:?}",
        properties.max_compute_work_group_count
    );
    println!(
        "Max work_group_size:   {:?}",
        properties.max_compute_work_group_size
    );
    println!(
        "Max invocations:       {}",
        properties.max_compute_work_group_invocations
    );
    println!(
        "Max storage_buffer:    {}",
        properties.max_storage_buffer_range
    );
    println!(
        "Max uniform_buffer:    {}",
        properties.max_uniform_buffer_range
    );
    println!("Timestamp period (ns): {}", properties.timestamp_period);
    println!("-----------------------------");
}

fn calc_min_xy(points: &[PointXYZPadded]) -> (f32, f32) {
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);

    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
    }

    (min_x, min_y)
}

pub fn extract_cluster(pcd: Vec<PointXYZPadded>) -> Result<HashMap<(i32, i32), HeightStats>, Box<dyn std::error::Error>> {
    let library = VulkanLibrary::new().unwrap();
    let required_extensions = InstanceExtensions::empty();
    let instance = Instance::new(
        library,
        InstanceCreateInfo {
            enabled_extensions: required_extensions,
            flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
            max_api_version: Some(Version::V1_3),
            ..Default::default()
        },
    )
    .expect("Failed to create instance!");

    for device_extension in instance.enumerate_physical_devices().unwrap() {
        display_info(&device_extension);
    }

    let physical_device = instance
        .enumerate_physical_devices()
        .expect("Could not enumerate devices!")
        .next()
        .expect("No devices available!");

    let queue_family_index = physical_device
        .queue_family_properties()
        .iter()
        .enumerate()
        .position(|(_, queue_family_properties)| {
            queue_family_properties
                .queue_flags
                .intersects(QueueFlags::COMPUTE)
        })
        .expect("Could not find a compute queue family!") as u32;

    let (device, mut queues) = Device::new(
        physical_device,
        DeviceCreateInfo {
            queue_create_infos: vec![QueueCreateInfo {
                queue_family_index,
                ..Default::default()
            }],
            enabled_extensions: DeviceExtensions {
                khr_storage_buffer_storage_class: true,
                khr_shader_non_semantic_info: true,
                ..DeviceExtensions::empty()
            },
            ..Default::default()
        },
    )
    .expect("Failed to create device!");

    let queue = queues.next().unwrap();

    let memory_allocator = Arc::new(StandardMemoryAllocator::new_default(device.clone()));

    // Allocate the memory for the points
    let points_num = pcd.len();
    println!("Points num: {}", points_num);

    let mut uniform = Uniform {
        min_xy: [0.0, 0.0],
        inv_grid: 1.0 / 0.5,  // 1.0 / grid_size
        max_grid_x: 500.0,
    };

    let min_xy = calc_min_xy(&pcd);
    uniform.min_xy = [min_xy.0, min_xy.1];
    println!("Min XY: ({}, {})", uniform.min_xy[0], uniform.min_xy[1]);
    println!("Inv grid: {}", uniform.inv_grid);

    let staging_buffer = Buffer::from_iter(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::TRANSFER_SRC,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
            ..Default::default()
        },
        pcd.clone(),
    )
    .expect("Failed to create staging buffer!");

    let input_points_buffer = Buffer::new_slice::<PointXYZPadded>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        points_num as u64,
    )
    .expect("Failed to create input buffer!");

    let uniform_buffer = Buffer::from_data(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::UNIFORM_BUFFER,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
            ..Default::default()
        },
        uniform,
    )
    .expect("Failed to create uniform buffer!");

    let pointxyz_grid_buffer = Buffer::new_slice::<PointXYZGridXY>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_SRC,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        points_num as u64,
    )
    .expect("Failed to create output buffer!");

    let staging_pointxyz_grid_buffer = Buffer::new_slice::<PointXYZGridXY>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_RANDOM_ACCESS,
            ..Default::default()
        },
        points_num as u64,
    )
    .expect("Failed to create staging output buffer!");

    let grid_num = 10000; // 100 x 100

    let count_buffer = Buffer::new_slice::<u32>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_DST, 
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        grid_num,
    )
    .expect("Failed to create count buffer!");

    let min_buffer = Buffer::new_slice::<u32>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        grid_num,
    )
    .expect("Failed to create min buffer!");

    let max_buffer = Buffer::new_slice::<u32>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        grid_num,
    )
    .expect("Failed to create max buffer!");

    let index_count_buffer = Buffer::new_sized::<u32>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_SRC,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
    )
    .expect("Failed to create index count buffer!");

    let staging_index_count_buffer = Buffer::new_sized::<u32>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_HOST
                | MemoryTypeFilter::HOST_RANDOM_ACCESS,
            ..Default::default()
        },
    )
    .expect("Failed to create staging index count buffer!");

    let pointxyz_buffer = Buffer::new_slice::<PointXYZ>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::STORAGE_BUFFER | BufferUsage::TRANSFER_SRC,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
        points_num as u64,
    )
    .expect("Failed to create output buffer!");

    let staging_pointxyz_buffer = Buffer::new_slice::<PointXYZ>(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::TRANSFER_DST,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_RANDOM_ACCESS,
            ..Default::default()
        },
        points_num as u64,
    )
    .expect("Failed to create staging output buffer!");

    mod cs_01 {
        vulkano_shaders::shader! {
            ty: "compute",
            path: "src/shaders/calc_grid.comp",
        }
    }

    mod cs_02 {
        vulkano_shaders::shader! {
            ty: "compute",
            path: "src/shaders/calc_statistics.comp",
        }
    }

    let shader_01 = cs_01::load(device.clone()).expect("Failed to create shader module");
    let shader_02 = cs_02::load(device.clone()).expect("Failed to create shader module");

    let cs_01 = shader_01.entry_point("main").unwrap();
    let cs_02 = shader_02.entry_point("main").unwrap();
    let stage_01 = PipelineShaderStageCreateInfo::new(cs_01);
    let stage_02 = PipelineShaderStageCreateInfo::new(cs_02);
    let layout = PipelineLayout::new(
        device.clone(),
        PipelineDescriptorSetLayoutCreateInfo::from_stages([&stage_01, &stage_02])
        .into_pipeline_layout_create_info(device.clone())
        .unwrap(),
    )
    .unwrap();

    let compute_pipeline_01 = ComputePipeline::new(
        device.clone(),
        None,
        ComputePipelineCreateInfo::stage_layout(stage_01, layout.clone())
    )
    .expect("Failed to create compute pipeline");

    let compute_pipeline_02 = ComputePipeline::new(
        device.clone(),
        None,
        ComputePipelineCreateInfo::stage_layout(stage_02, layout.clone())
    )
    .expect("Failed to create compute pipeline");

    let descriptor_set_allocator = Arc::new(StandardDescriptorSetAllocator::new(device.clone(), Default::default()));
    let pipeline_layout_01 = compute_pipeline_01.layout();
    let descriptor_set_layout_01 = pipeline_layout_01.set_layouts();
    let descriptor_set_layout_index = 0;
    let descriptor_set_layouts = descriptor_set_layout_01
        .get(descriptor_set_layout_index)
        .unwrap();

    let descriptor_set_01 = DescriptorSet::new(
        descriptor_set_allocator.clone(),
        descriptor_set_layouts.clone(),
        [
            WriteDescriptorSet::buffer(0, input_points_buffer.clone()),
            WriteDescriptorSet::buffer(1, uniform_buffer.clone()),
            WriteDescriptorSet::buffer(2, pointxyz_grid_buffer.clone()),
            WriteDescriptorSet::buffer(3, min_buffer.clone()),
            WriteDescriptorSet::buffer(4, max_buffer.clone()),
        ],
        [],
    )
    .unwrap();

    let descriptor_set_02 = DescriptorSet::new(
        descriptor_set_allocator.clone(),
        descriptor_set_layouts.clone(),
        [
            WriteDescriptorSet::buffer(0, input_points_buffer.clone()),
            WriteDescriptorSet::buffer(1, uniform_buffer.clone()),
            WriteDescriptorSet::buffer(2, pointxyz_grid_buffer.clone()),
            WriteDescriptorSet::buffer(3, min_buffer.clone()),
            WriteDescriptorSet::buffer(4, max_buffer.clone()),
            WriteDescriptorSet::buffer(5, index_count_buffer.clone()),
            WriteDescriptorSet::buffer(6, pointxyz_buffer.clone()),
        ],
        [],
    )
    .unwrap();

    let command_buffer_allocator = StandardCommandBufferAllocator::new(
        device.clone(),
        Default::default(),
    );

    let mut command_buffer_builder = AutoCommandBufferBuilder::primary(
        Arc::new(command_buffer_allocator),
        queue.queue_family_index(),
        CommandBufferUsage::OneTimeSubmit,
    )
    .unwrap();

    const LOCAL_SIZE: u32 = 256;
    let group_count_x_01 = (points_num as u32 + LOCAL_SIZE - 1) / LOCAL_SIZE;
    let work_group_counts_01 = [group_count_x_01, 1, 1];

    let group_count_x_02 = (grid_num as u32 + LOCAL_SIZE - 1) / LOCAL_SIZE;
    let work_group_counts_02 = [group_count_x_02, 1, 1];

    unsafe {
        command_buffer_builder
            .copy_buffer(CopyBufferInfo::buffers(
                staging_buffer.clone(),
                input_points_buffer.clone(),
            ))
            .unwrap()
            // .fill_buffer(count_buffer.clone(), 0u32)
            // .unwrap()
            .fill_buffer(min_buffer.clone(), u32::MAX)
            .unwrap()
            .fill_buffer(max_buffer.clone(), 0u32)
            .unwrap()
            .bind_pipeline_compute(compute_pipeline_01.clone())
            .unwrap()
            .bind_descriptor_sets(
                PipelineBindPoint::Compute, 
                compute_pipeline_01.layout().clone(), 
                descriptor_set_layout_index as u32,
                descriptor_set_01.clone(),
            )
            .unwrap()
            .dispatch(work_group_counts_01)
            .unwrap()
            .bind_descriptor_sets(
                PipelineBindPoint::Compute, 
                compute_pipeline_02.layout().clone(), 
                descriptor_set_layout_index as u32,
                descriptor_set_02.clone(),
            )
            .unwrap()
            .dispatch(work_group_counts_02)
            .unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                index_count_buffer.clone(),
                staging_index_count_buffer.clone(),
            ))
            .unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                pointxyz_buffer.clone(),
                staging_pointxyz_buffer.clone(),
            ))
            .unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                pointxyz_grid_buffer.clone(),
                staging_pointxyz_grid_buffer.clone(),
            ))
            .unwrap();
    }

    let command_buffer = command_buffer_builder.build().unwrap();

    let compute_start_time = Instant::now();
    let future = sync::now(device.clone())
        .then_execute(queue.clone(), command_buffer)
        .unwrap()
        .then_signal_fence_and_flush()
        .unwrap();

    future.wait(None).unwrap();
    let compute_end_time = compute_start_time.elapsed();

    let temp_output_buffer = staging_pointxyz_grid_buffer.read().unwrap();
    let temp_output_data = temp_output_buffer[..points_num].to_vec();

    let index_count_buffer = staging_index_count_buffer.read().unwrap();
    println!("Index count: {}", *index_count_buffer);

    let extracted_points = staging_pointxyz_buffer.read().unwrap();
    let extratcted_points_vec = extracted_points[..10 as usize].to_vec();
    println!("Extracted points (first 10):");
    for (i, p) in extratcted_points_vec.iter().enumerate() {
        println!("Point {}: x = {}, y = {}, z = {}", i, p.x, p.y, p.z);
    }

    println!("=== Run Result ===");
    println!("GPU computation time: {:?}", compute_end_time);
    println!("------------------\n");

    println!("First 10 points with grid ID:");
    for (i, p) in temp_output_data.iter().enumerate().take(10) {
        println!("Point {}: x = {}, y = {}, z = {}, grid_x = {}, grid_y = {}", i, p.x, p.y, p.z, p.grid_x, p.grid_y);
    }

    let height_map: HashMap<(i32, i32), HeightStats> = voxel2d_grid_id(&temp_output_data, uniform.max_grid_x as i32);
    println!("Height map size: {}", height_map.len());
    // for ((gx, gy), stats) in &height_map {
    //     println!("Grid({}, {}): Height: {} ~ {}, Mean: {}, Points: {}",
    //         gx, gy, stats.min_z, stats.max_z, stats.mean_z, stats.points.len());
    // }
    // println!();

    Ok(height_map)

}

fn voxel2d_grid_id(points: &[PointXYZGridXY], max_grid_x: i32) -> HashMap<(i32, i32), HeightStats> {
    let mut grid_map: HashMap<(i32, i32), Vec<PointXYZ>> = HashMap::new();

    for p in points {
        // let packed_id = p.grid_id as i32;  // floatからintへ
        // let grid_x = packed_id % max_grid_x;
        // let grid_y = packed_id / max_grid_x;

        if grid_map.len() < 15 {
            println!("Debug: grid_x = {}, grid_y = {}", 
                p.grid_x, p.grid_y);
        }

        grid_map
            .entry((p.grid_x, p.grid_y))
            .or_insert_with(Vec::new)
            .push(PointXYZ {
                x: p.x,
                y: p.y,
                z: p.z,
            });
    }

    // 統計計算（同じ）
    grid_map.into_iter().map(|(key, mut points)| {
        points.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());
        let stats = HeightStats {
            max_z: points.last().unwrap().z,
            min_z: points.first().unwrap().z,
            mean_z: points.iter().map(|p| p.z).sum::<f32>() / points.len() as f32,
            points,
        };
        (key, stats)
    })
    .collect()
}