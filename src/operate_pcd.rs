use pcd_rs::{PcdDeserialize, PcdSerialize, Reader, WriterInit};


#[derive(Clone, Debug, PcdDeserialize, PcdSerialize)]
pub struct PointXYZ {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Debug, PcdDeserialize, PcdSerialize)]
pub struct PointXYZRGB {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rgb: f32,
}

#[derive(Clone, Debug, PcdDeserialize, PcdSerialize)]
pub struct PointXYZNXNYNZ {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub normal_x: f32,
    pub normal_y: f32,
    pub normal_z: f32,
}

pub fn load_pcd_xyz(file_path: &str) -> Result<Vec<PointXYZ>, Box<dyn std::error::Error>> {
    let reader = match Reader::open(file_path) {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening PCD file: {}", e);
            return Err(e.into());
        }
    };

    let points: Vec<PointXYZ> = match reader.collect() {
        Ok(points) => points,
        Err(e) => {
            eprintln!("Error reading PCD file: {}", e);
            return Err(e.into());
        }
    };

    Ok(points)
}

pub fn load_pcd_xyz_nxnynz(file_path: &str) -> Result<Vec<PointXYZ>, Box<dyn std::error::Error>> {
    let reader = match Reader::open(file_path) {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening PCD file: {}", e);
            return Err(e.into());
        }
    };

    let points: Vec<PointXYZNXNYNZ> = match reader.collect() {
        Ok(points) => points,
        Err(e) => {
            eprintln!("Error reading PCD file: {}", e);
            return Err(e.into());
        }
    };

    let points_xyz: Vec<PointXYZ> = points.into_iter().map(|p| PointXYZ { x: p.x, y: p.y, z: p.z }).collect();

    Ok(points_xyz)
}

pub fn load_pcd_xyz_rgb(file_path: &str) -> Result<Vec<PointXYZ>, Box<dyn std::error::Error>> {
    let reader = match Reader::open(file_path) {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening PCD file: {}", e);
            return Err(e.into());
        }
    };

    let points: Vec<PointXYZRGB> = match reader.collect() {
        Ok(points) => points,
        Err(e) => {
            eprintln!("Error reading PCD file: {}", e);
            return Err(e.into());
        }
    };

    let points_xyz: Vec<PointXYZ> = points.into_iter().map(|p| PointXYZ { x: p.x, y: p.y, z: p.z }).collect();

    Ok(points_xyz)
}

pub fn save_pcd_xyz(
    points: &[PointXYZ],
    file_path: &str
) -> Result<(), Box<dyn std::error::Error>> {
    let mut writer = WriterInit {
        width: 1,
        height: points.len() as u64,
        viewpoint: Default::default(),
        data_kind: pcd_rs::DataKind::Ascii,
        schema: None,
    }
    .create(file_path)?;

    for point in points {
        writer.push(point)?;
    }
    writer.finish()?;

    Ok(())
}
