use pcd_rs::{PcdDeserialize, PcdSerialize};
use vulkano::buffer::BufferContents;

use crate::{operate_pcd::PointXYZ};

#[derive(Debug)]
pub struct HeightStats {
    pub max_z: f32,
    pub min_z: f32,
    pub mean_z: f32,
    pub points: Vec<PointXYZ>,
}

#[derive(Debug, serde::Serialize)]
pub struct HeightMapJSON {
    grid_x: i32,
    grid_y: i32,
    max_z: f32,
    min_z: f32,
    mean_z: f32,
    points_num: usize,
}

#[derive(Clone, Debug, PcdDeserialize, PcdSerialize, BufferContents)]
#[repr(C)]
pub struct PointXYZPadded {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub padding: f32, // 16 bytes alignment
}